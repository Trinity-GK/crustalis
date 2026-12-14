//! `/admin/content/{type}`: items of a content type other than pages, such as posts. They are
//! stored as pages (see `docs/content-types.md`), so revisions, translations, the trash and tags
//! work on them through the page screens' own routes.

use std::collections::BTreeMap;

use laravel::auth::Auth;
use laravel::http::{Next, middleware};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

use crate::admin::pages;
use crate::models::{Page as CmsPage, PageLock, PagePolicy, PageRevision, PageStatus, PageTranslation};
use crate::support::content_checks::saved_draft;
use crate::support::content_checks::{self};
use crate::support::content_types::{self, Action, ContentType};
use crate::support::editing::{self, Changes};
use cms_kernel::events::ContentChanged;
use cms_kernel::http::precognition::Form;
use cms_kernel::models::User;
use cms_kernel::support::queries::escape_like;
use cms_kernel::support::settings;

#[laravel::input(fills = CmsPage)]
#[validate(authenticated)]
pub struct NewEntry {
    #[validate(required, max_length(255))]
    title: String,
    #[transform(lowercase)]
    #[validate(bail, required, max_length(255), regex(r"\A[a-z0-9]+(?:-[a-z0-9]+)*\z").message("The slug may only contain lowercase letters, numbers and single dashes."), unique(CmsPage::slug, filter = CmsPage::site_id.eq(cms_kernel::support::sites::current_id())))]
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
    /// Checked to be an image in the library by `page_seo::check_share_image`.
    seo_image_id: Option<u64>,
    #[serde(default)]
    noindex: bool,
    #[fill(skip)]
    #[serde(default)]
    #[validate(max_items(10), each(max_length(40)))]
    tags: Vec<String>,
    #[fill(skip)]
    #[serde(default)]
    /// Checked against the type's schema by `ContentType::check`.
    fields: serde_json::Map<String, serde_json::Value>,
}

#[laravel::input(fills = CmsPage)]
#[validate(authorize(PagePolicy::update, route("page")))]
pub struct EditEntry {
    #[validate(required, max_length(255))]
    title: String,
    #[transform(lowercase)]
    #[validate(bail, required, max_length(255), regex(r"\A[a-z0-9]+(?:-[a-z0-9]+)*\z").message("The slug may only contain lowercase letters, numbers and single dashes."), unique(CmsPage::slug, ignore = route("page"), filter = CmsPage::site_id.eq(cms_kernel::support::sites::current_id())))]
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
    /// Checked to be an image in the library by `page_seo::check_share_image`.
    seo_image_id: Option<u64>,
    #[serde(default)]
    noindex: bool,
    #[fill(skip)]
    #[serde(default)]
    #[validate(max_items(10), each(max_length(40)))]
    tags: Vec<String>,
    #[fill(skip)]
    #[serde(default)]
    /// Checked against the type's schema by `ContentType::check`.
    fields: serde_json::Map<String, serde_json::Value>,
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

/// Who may write items of the type in the address, checked before the input is: a live check
/// (Precognition) answers before the handler runs, so the handler can't be the one to refuse.
#[middleware]
pub async fn may(auth: Auth<User>, request: Request, next: Next, action: Action) -> laravel::Result<Response> {
    let kind = kind(request.route("content_type").unwrap_or_default())?;
    let Some(user) = auth.user().await? else {
        laravel::abort!(403);
    };
    authorize(&user, kind, action).await?;

    Ok(next.run(request).await)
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
            // Last edited first, as on the pages list: drafts have no publish date and would sink.
            .order_by(CmsPage::updated_at.desc())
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
            "values" => BTreeMap::<String, serde_json::Value>::new(),
            "previews" => content_types::Previews::default(),
            "tags" => Vec::<String>::new(),
            "revisions" => Vec::<PageRevision>::new(),
            "canPublish" => kind.allows(&user, Action::Publish).await?,
            "canEdit" => true,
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
    let entry = editing::create(&user, kind, input.into()).await?;
    inertia::flash("toast", "Saved.")?;

    Ok(pages::editor(&entry))
}

pub async fn edit(
    Authenticated(user): Authenticated<User>,
    Params((key, id)): Params<(String, u64)>,
) -> laravel::Result<Page> {
    let kind = kind(&key)?;
    authorize(&user, kind, Action::Edit).await?;
    let item = find(kind, id).await?;
    // A live entry is changed only by those who may publish it: entries have no approval step yet,
    // so the editor says so instead of failing on Save (`pages::refuse_unapprovable`).
    let can_edit = !user.can(PagePolicy::edits_need_approval, &item).await?;

    let revisions = PageRevision::latest(item.id, "", 20).await?;
    let translation_revisions = PageRevision::query()
        .filter(PageRevision::page_id.eq(item.id) & PageRevision::locale.ne(""))
        .order_by(PageRevision::id.desc())
        .limit(100)
        .get()
        .await?;
    let translations = PageTranslation::of(&item).await?;
    let values = kind.values(&item);

    Ok(inertia::render(
        "admin/entries/Form",
        props! {
            "lock" => PageLock::claim(&item, &user, false).await?,
            "contentType" => kind,
            "previews" => kind.previews(&values).await?,
            "values" => values,
            "tags" => item.tags().get().await?.into_iter().map(|tag| tag.name).collect::<Vec<_>>(),
            "seoImage" => crate::support::page_seo::share_image_thumb(item.seo_image_id).await?,
            "panels" => crate::hooks::editor_panels(&item, &user).await?,
            "checks" => content_checks::run(saved_draft(&item)).await?,
            "blockPublishingWithErrors" => settings::current().await?.block_publishing_with_errors,
            "entry" => item,
            revisions,
            translations,
            "translationRevisions" => translation_revisions,
            "languages" => pages::languages(),
            "canPublish" => kind.allows(&user, Action::Publish).await?,
            "canEdit" => can_edit,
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
    let version = input.version;
    editing::update(&user, &mut item, input.into(), version).await?;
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
    editing::trash(&user, &mut item).await?;
    inertia::flash("toast", "Moved to the trash.")?;

    Ok(Redirect::to(index_path(kind)))
}

impl From<NewEntry> for Changes {
    fn from(input: NewEntry) -> Self {
        Changes {
            title: input.title,
            slug: input.slug,
            excerpt: input.excerpt,
            body: input.body,
            status: input.status,
            published_at: input.published_at,
            seo_title: input.seo_title,
            seo_description: input.seo_description,
            seo_image_id: input.seo_image_id,
            noindex: input.noindex,
            parent_id: None,
            tags: input.tags,
            fields: input.fields,
        }
    }
}

impl From<EditEntry> for Changes {
    fn from(input: EditEntry) -> Self {
        Changes {
            title: input.title,
            slug: input.slug,
            excerpt: input.excerpt,
            body: input.body,
            status: input.status,
            published_at: input.published_at,
            seo_title: input.seo_title,
            seo_description: input.seo_description,
            seo_image_id: input.seo_image_id,
            noindex: input.noindex,
            parent_id: None,
            tags: input.tags,
            fields: input.fields,
        }
    }
}
