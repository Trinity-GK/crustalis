//! `/admin/content/{type}`: items of a content type other than pages, such as posts. They are
//! stored as pages (see `docs/content-types.md`), so revisions, translations, the trash and tags
//! work on them through the page screens' own routes.

use std::collections::BTreeMap;

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::json;

use crate::events::ContentChanged;
use crate::http::handlers::admin::pages::{draft, escape_like, saved_draft};
use crate::http::precognition::Form;
use crate::models::{Page as CmsPage, PageLock, PageRevision, PageStatus, User};
use crate::support::audit::Entry;
use crate::support::content_checks::{self, Draft};
use crate::support::content_types::{self, Action, ContentType};
use crate::support::{content_cache, seo, settings, tags};

#[laravel::input(fills = CmsPage)]
#[validate(authenticated)]
pub struct NewEntry {
    #[validate(required, max_length(255))]
    title: String,
    #[transform(lowercase)]
    #[validate(bail, required, max_length(255), regex(r"\A[a-z0-9]+(?:-[a-z0-9]+)*\z").message("The slug may only contain lowercase letters, numbers and single dashes."), unique(CmsPage::slug))]
    slug: String,
    #[validate(max_length(500))]
    excerpt: Option<String>,
    #[validate(required, max_length(100000))]
    body: String,
    status: PageStatus,
    /// When a published item goes live; empty means now. A later time schedules it.
    published_at: Option<Timestamp>,
    #[validate(max_length(120))]
    seo_title: Option<String>,
    #[validate(max_length(300))]
    seo_description: Option<String>,
    /// Checked to be an image in the library by `seo::check_share_image`.
    seo_image_id: Option<u64>,
    #[serde(default)]
    noindex: bool,
    #[fill(skip)]
    #[serde(default)]
    #[validate(max_items(10), each(max_length(40)))]
    tags: Vec<String>,
    #[fill(skip)]
    #[serde(default)]
    // Optional: an empty input arrives as null, which a plain `String` refuses as missing.
    fields: BTreeMap<String, Option<String>>,
}

#[laravel::input(fills = CmsPage)]
#[validate(authenticated)]
pub struct EditEntry {
    #[validate(required, max_length(255))]
    title: String,
    #[transform(lowercase)]
    #[validate(bail, required, max_length(255), regex(r"\A[a-z0-9]+(?:-[a-z0-9]+)*\z").message("The slug may only contain lowercase letters, numbers and single dashes."), unique(CmsPage::slug, ignore = route("page")))]
    slug: String,
    #[validate(max_length(500))]
    excerpt: Option<String>,
    #[validate(required, max_length(100000))]
    body: String,
    status: PageStatus,
    published_at: Option<Timestamp>,
    #[validate(max_length(120))]
    seo_title: Option<String>,
    #[validate(max_length(300))]
    seo_description: Option<String>,
    /// Checked to be an image in the library by `seo::check_share_image`.
    seo_image_id: Option<u64>,
    #[serde(default)]
    noindex: bool,
    #[fill(skip)]
    #[serde(default)]
    #[validate(max_items(10), each(max_length(40)))]
    tags: Vec<String>,
    #[fill(skip)]
    #[serde(default)]
    // Optional: an empty input arrives as null, which a plain `String` refuses as missing.
    fields: BTreeMap<String, Option<String>>,
    /// The item's `updated_at` when the form was loaded; a save over a newer version is refused.
    #[fill(skip)]
    #[serde(default)]
    version: Option<Timestamp>,
}

#[laravel::query]
pub struct EntryFilters {
    #[default]
    search: String,
    status: Option<PageStatus>,
}

/// The type named in the address; pages have their own screens, so only the other types count.
fn kind(key: &str) -> laravel::Result<&'static ContentType> {
    match content_types::find(key) {
        Some(kind) if kind.key != content_types::PAGE.key => Ok(kind),
        _ => laravel::abort!(404),
    }
}

async fn authorize(user: &User, kind: &ContentType, action: Action) -> laravel::Result<()> {
    match kind.allows(user, action).await? {
        true => Ok(()),
        false => laravel::abort!(403),
    }
}

/// An item of `kind` that isn't in the trash; anything else is a 404 here.
async fn find(kind: &ContentType, id: u64) -> laravel::Result<CmsPage> {
    match CmsPage::on_site().find(id).await? {
        Some(item) if content_types::of(&item).key == kind.key && !item.is_trashed() => Ok(item),
        _ => laravel::abort!(404),
    }
}

fn index_path(kind: &ContentType) -> String {
    format!("/admin/content/{}", kind.key)
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Params(key): Params<String>,
    Query(filters): Query<EntryFilters>,
) -> laravel::Result<Page> {
    let kind = kind(&key)?;
    authorize(&user, kind, Action::View).await?;

    let mut query = CmsPage::on_site().filter(CmsPage::content_type.eq(kind.key) & CmsPage::deleted_at.is_null());

    if let Some(status) = filters.status {
        query = query.filter(CmsPage::status.eq(status));
    }

    let search = filters.search.trim().to_owned();
    if !search.is_empty() {
        let pattern = format!("%{}%", escape_like(&search));
        query = query.filter(CmsPage::title.like(pattern.clone()) | CmsPage::slug.like(pattern));
    }

    let entries = async move || -> laravel::Result<_> {
        Ok(query
            .order_by(CmsPage::published_at.desc())
            .order_by(CmsPage::id.desc())
            .paginate(20)
            .await?
            .with_query_string())
    };

    Ok(inertia::render(
        "admin/entries/Index",
        props! {
            "contentType" => kind,
            entries => inertia::lazy(entries).live(inertia::on(&ContentChanged {})?),
            "filters" => json!({ "search": search, "status": filters.status }),
            "canCreate" => kind.allows(&user, Action::Create).await?,
            "canDelete" => kind.allows(&user, Action::Delete).await?,
        },
    ))
}

pub async fn create(Authenticated(user): Authenticated<User>, Params(key): Params<String>) -> laravel::Result<Page> {
    let kind = kind(&key)?;
    authorize(&user, kind, Action::Create).await?;

    Ok(inertia::render(
        "admin/entries/Form",
        props! {
            "contentType" => kind,
            "entry" => None::<CmsPage>,
            "seoImage" => None::<String>,
            "values" => BTreeMap::<String, String>::new(),
            "tags" => Vec::<String>::new(),
            "revisions" => Vec::<PageRevision>::new(),
            "canPublish" => kind.allows(&user, Action::Publish).await?,
            "checks" => Vec::<content_checks::Problem>::new(),
            "blockPublishingWithErrors" => settings::current().await?.block_publishing_with_errors,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(key): Params<String>,
    Form(input): Form<NewEntry>,
) -> laravel::Result<Redirect> {
    let kind = kind(&key)?;
    authorize(&user, kind, Action::Create).await?;

    if input.status == PageStatus::Published && !kind.allows(&user, Action::Publish).await? {
        invalid!(status => "Your role can't publish this. Save it as a draft for an editor to publish.");
    }

    let fields = kind.check(&input.fields)?;
    seo::check_share_image(input.seo_image_id).await?;
    if input.status == PageStatus::Published {
        content_checks::guard_publishing(draft!(input)).await?;
    }
    let published_at = match input.status {
        PageStatus::Published => Some(input.published_at.unwrap_or_else(|| laravel::now().timestamp())),
        PageStatus::Draft => None,
    };

    let item = create!(CmsPage {
        author_id: user.id,
        content_type: kind.key,
        fields,
        published_at,
        ..&input
    })
    .await?;
    item.tags().sync(tags::ids_for(&input.tags).await?).await?;
    content_cache::changed().await?;

    Entry::new(
        "entry.created",
        format!("Created {} “{}”", kind.singular.to_lowercase(), item.title),
    )
    .by(user.id)
    .on(kind.key, item.id)
    .with(json!({ "status": item.status }))
    .record()
    .await;

    inertia::flash("toast", "Saved.")?;

    Ok(Redirect::to(index_path(kind)))
}

pub async fn edit(
    Authenticated(user): Authenticated<User>,
    Params((key, id)): Params<(String, u64)>,
) -> laravel::Result<Page> {
    let kind = kind(&key)?;
    authorize(&user, kind, Action::Edit).await?;
    let item = find(kind, id).await?;

    let revisions = PageRevision::query()
        .filter(PageRevision::page_id.eq(item.id))
        .order_by(PageRevision::id.desc())
        .limit(20)
        .get()
        .await?;

    Ok(inertia::render(
        "admin/entries/Form",
        props! {
            "lock" => PageLock::claim(&item, &user, false).await?,
            "contentType" => kind,
            "values" => kind.values(&item),
            "tags" => item.tags().get().await?.into_iter().map(|tag| tag.name).collect::<Vec<_>>(),
            "seoImage" => seo::share_image_thumb(item.seo_image_id).await?,
            "previews" => crate::http::handlers::admin::page_previews::listed(item.id).await?,
            "checks" => content_checks::run(saved_draft(&item)).await?,
            "blockPublishingWithErrors" => settings::current().await?.block_publishing_with_errors,
            "entry" => item,
            revisions,
            "canPublish" => kind.allows(&user, Action::Publish).await?,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params((key, id)): Params<(String, u64)>,
    Form(input): Form<EditEntry>,
) -> laravel::Result<Redirect> {
    let kind = kind(&key)?;
    authorize(&user, kind, Action::Edit).await?;
    let mut item = find(kind, id).await?;

    // Pages send such edits for approval; other types don't have that workflow yet, so someone
    // who can't publish can't change what's live either.
    let can_publish = kind.allows(&user, Action::Publish).await?;
    if !can_publish && (input.status != item.status || item.is_published()) {
        invalid!(status => "Your role can't change published items or publish them.");
    }

    let fields = kind.check(&input.fields)?;
    seo::check_share_image(input.seo_image_id).await?;
    PageLock::check_save(&item, &user, input.version).await?;
    if input.status == PageStatus::Published {
        content_checks::guard_publishing(draft!(input)).await?;
    }
    let published_at = match input.status {
        PageStatus::Published => Some(
            input
                .published_at
                .or(item.published_at)
                .unwrap_or_else(|| laravel::now().timestamp()),
        ),
        PageStatus::Draft => None,
    };

    PageRevision::snapshot(&item, Some(user.id)).await?;

    let was = item.status;
    update!(item {
        fields,
        published_at,
        ..&input
    })
    .await?;
    item.tags().sync(tags::ids_for(&input.tags).await?).await?;
    content_cache::changed().await?;

    let event = match (was, item.status) {
        (PageStatus::Draft, PageStatus::Published) => "entry.published",
        (PageStatus::Published, PageStatus::Draft) => "entry.unpublished",
        _ => "entry.updated",
    };

    Entry::new(
        event,
        format!("Saved {} “{}”", kind.singular.to_lowercase(), item.title),
    )
    .by(user.id)
    .on(kind.key, item.id)
    .record()
    .await;

    inertia::flash("toast", "Saved.")?;

    Ok(Redirect::to(format!("{}/{}/edit", index_path(kind), item.id)))
}

/// Moves an item to the trash, where pages go too; it can be restored from there.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params((key, id)): Params<(String, u64)>,
) -> laravel::Result<Redirect> {
    let kind = kind(&key)?;
    authorize(&user, kind, Action::Delete).await?;
    let mut item = find(kind, id).await?;

    update!(item {
        deleted_at: laravel::now()
    })
    .await?;

    Entry::new(
        "entry.trashed",
        format!("Moved {} “{}” to the trash", kind.singular.to_lowercase(), item.title),
    )
    .by(user.id)
    .on(kind.key, item.id)
    .record()
    .await;

    inertia::flash("toast", "Moved to the trash.")?;

    Ok(Redirect::to(index_path(kind)))
}
