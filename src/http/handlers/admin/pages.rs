use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::json;

use crate::events::{ContentChanged, PageSaved};
use crate::http::precognition::Form;
use crate::models::{
    Page as CmsPage, PageChange, PageLock, PagePolicy, PageRevision, PageStatus, PageTranslation, Proposal, User,
};
use crate::modules::page_fields;
use crate::support::audit::Entry;
use crate::support::content_checks::{self, Draft};
use crate::support::i18n::LocaleConfig;
use crate::support::{content_cache, content_types, page_paths, seo, settings, tags};
use ts_rs::TS;

/// The checks' view of a page or entry form's input.
macro_rules! draft {
    ($input:expr) => {
        Draft {
            title: $input.title.clone(),
            body: $input.body.clone(),
            excerpt: $input.excerpt.clone(),
            seo_title: $input.seo_title.clone(),
            seo_description: $input.seo_description.clone(),
            has_share_image: $input.seo_image_id.is_some(),
            has_generated_card: true,
        }
    };
}
pub(crate) use draft;

#[laravel::input(fills = CmsPage)]
#[validate(authorize(PagePolicy::create))]
pub struct NewPage {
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
    /// When a published page goes live; empty means now. A later time schedules it.
    published_at: Option<Timestamp>,
    #[validate(max_length(120))]
    seo_title: Option<String>,
    #[validate(max_length(300))]
    seo_description: Option<String>,
    /// Checked to be an image in the library by `seo::check_share_image`.
    seo_image_id: Option<u64>,
    #[serde(default)]
    noindex: bool,
    #[validate(exists(CmsPage::id))]
    parent_id: Option<u64>,
    #[fill(skip)]
    #[serde(default)]
    #[validate(max_items(10), each(max_length(40)))]
    tags: Vec<String>,
    /// Module page fields, `{ module: { key: value } }`; checked by `page_fields::accept`.
    #[fill(skip)]
    #[serde(default)]
    fields: serde_json::Map<String, serde_json::Value>,
}

#[laravel::input(fills = CmsPage)]
#[validate(authorize(PagePolicy::update, route("page")))]
pub struct EditPage {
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
    /// When a published page goes live; empty means now. A later time schedules it.
    published_at: Option<Timestamp>,
    #[validate(max_length(120))]
    seo_title: Option<String>,
    #[validate(max_length(300))]
    seo_description: Option<String>,
    /// Checked to be an image in the library by `seo::check_share_image`.
    seo_image_id: Option<u64>,
    #[serde(default)]
    noindex: bool,
    #[validate(exists(CmsPage::id))]
    parent_id: Option<u64>,
    #[fill(skip)]
    #[serde(default)]
    #[validate(max_items(10), each(max_length(40)))]
    tags: Vec<String>,
    /// Module page fields, `{ module: { key: value } }`; checked by `page_fields::accept`.
    #[fill(skip)]
    #[serde(default)]
    fields: serde_json::Map<String, serde_json::Value>,
    /// The page's `updated_at` when the form was loaded; a save over a newer version is refused.
    #[fill(skip)]
    #[serde(default)]
    version: Option<Timestamp>,
}

#[laravel::query]
pub struct PageFilters {
    #[default]
    search: String,
    status: Option<PageStatus>,
}

pub async fn index(user: Authenticated<User>, Query(filters): Query<PageFilters>) -> laravel::Result<Page> {
    user.authorize(PagePolicy::view_any, ()).await?;

    let mut query =
        CmsPage::on_site().filter(CmsPage::content_type.eq(content_types::PAGE.key) & CmsPage::deleted_at.is_null());

    if let Some(status) = filters.status {
        query = query.filter(CmsPage::status.eq(status));
    }

    let search = filters.search.trim().to_owned();
    if !search.is_empty() {
        let pattern = format!("%{}%", escape_like(&search));
        query = query.filter(CmsPage::title.like(pattern.clone()) | CmsPage::slug.like(pattern));
    }

    let pages = async move || -> laravel::Result<_> {
        Ok(query
            .order_by(CmsPage::updated_at.desc())
            .order_by(CmsPage::id.desc())
            .paginate(20)
            .await?
            .with_query_string())
    };

    let trashed = async || {
        CmsPage::on_site()
            .filter(CmsPage::deleted_at.is_not_null())
            .count()
            .await
    };
    let awaiting_approval = async || PageChange::query().pluck(PageChange::page_id).await;

    // The list follows other people's edits while it's open (see `ContentChanged`).
    Ok(inertia::render(
        "admin/pages/Index",
        props! {
            pages => inertia::lazy(pages).live(inertia::on(&ContentChanged {})?),
            trashed => inertia::lazy(trashed).live(inertia::on(&ContentChanged {})?),
            "awaitingApproval" => inertia::lazy(awaiting_approval).live(inertia::on(&ContentChanged {})?),
            "filters" => json!({ "search": search, "status": filters.status }),
            "canPublish" => user.can(PagePolicy::publish, ()).await?,
        },
    ))
}

pub async fn create(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(PagePolicy::create, ()).await?;

    Ok(inertia::render(
        "admin/pages/Form",
        props! {
            "page" => None::<CmsPage>,
            "seoImage" => None::<String>,
            "tags" => Vec::<String>::new(),
            "revisions" => Vec::<PageRevision>::new(),
            "translations" => Vec::<PageTranslation>::new(),
            "languages" => languages(),
            "parents" => parents().await?,
            "fieldSections" => page_fields::sections(),
            "fieldValues" => page_fields::json(0).await?,
            "canPublish" => user.can(PagePolicy::publish, ()).await?,
            "checks" => Vec::<content_checks::Problem>::new(),
            "blockPublishingWithErrors" => settings::current().await?.block_publishing_with_errors,
        },
    ))
}

pub async fn store(Authenticated(user): Authenticated<User>, Form(input): Form<NewPage>) -> laravel::Result<Redirect> {
    if input.status == PageStatus::Published && !user.can(PagePolicy::publish, ()).await? {
        invalid!(status => "Your role can't publish pages. Save it as a draft for an editor to publish.");
    }

    if let Some(parent) = input.parent_id
        && !page_paths::may_nest(None, parent).await?
    {
        invalid!(parent_id => "A page can't sit under itself, a page below it, or more than 8 levels deep.");
    }

    let fields = page_fields::accept(&input.fields)?;
    seo::check_share_image(input.seo_image_id).await?;
    if input.status == PageStatus::Published {
        content_checks::guard_publishing(draft!(input)).await?;
    }

    let published_at = match input.status {
        PageStatus::Published => Some(input.published_at.unwrap_or_else(|| laravel::now().timestamp())),
        PageStatus::Draft => None,
    };

    let page = create!(CmsPage {
        author_id: user.id,
        published_at,
        ..&input
    })
    .await?;
    page.tags().sync(tags::ids_for(&input.tags).await?).await?;
    page_fields::save(page.id, &fields).await?;
    content_cache::changed().await?;

    Entry::new("page.created", format!("Created page “{}”", page.title))
        .by(user.id)
        .on("page", page.id)
        .with(json!({ "status": page.status }))
        .record()
        .await;

    inertia::flash("toast", "Page created.")?;

    Ok(redirect!(index))
}

/// 404 unless `page` is a page: other content types have their own screens and permissions
/// (`admin::entries`), which these handlers' page-only checks would skip.
pub fn only_pages(page: &CmsPage) -> laravel::Result<()> {
    laravel::abort_unless(content_types::of(page).key == content_types::PAGE.key, 404)
}

pub async fn edit(user: Authenticated<User>, page: CmsPage) -> laravel::Result<Page> {
    only_pages(&page)?;
    user.authorize(PagePolicy::update, &page).await?;

    let revisions = PageRevision::query()
        .filter(PageRevision::page_id.eq(page.id))
        .order_by(PageRevision::id.desc())
        .limit(20)
        .get()
        .await?;

    Ok(inertia::render(
        "admin/pages/Form",
        props! {
            "translations" => PageTranslation::of(&page).await?,
            "tags" => page.tags().get().await?.into_iter().map(|tag| tag.name).collect::<Vec<_>>(),
            "changes" => pending_changes(&page).await?,
            "fieldSections" => page_fields::sections(),
            "fieldValues" => page_fields::json(page.id).await?,
            "seoImage" => seo::share_image_thumb(page.seo_image_id).await?,
            "panels" => crate::modules::editor_panels(&page, &user).await?,
            "checks" => content_checks::run(saved_draft(&page)).await?,
            "blockPublishingWithErrors" => settings::current().await?.block_publishing_with_errors,
            page,
            revisions,
            "languages" => languages(),
            "parents" => parents().await?,
            "canPublish" => user.can(PagePolicy::publish, ()).await?,
            "lock" => PageLock::claim(&page, &user, false).await?,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut page: CmsPage,
    Form(input): Form<EditPage>,
) -> laravel::Result<Redirect> {
    only_pages(&page)?;
    if input.status != page.status && !user.can(PagePolicy::publish, ()).await? {
        invalid!(status => "Your role can't publish or unpublish pages.");
    }

    if let Some(parent) = input.parent_id
        && !page_paths::may_nest(Some(page.id), parent).await?
    {
        invalid!(parent_id => "A page can't sit under itself, a page below it, or more than 8 levels deep.");
    }

    let fields = page_fields::accept(&input.fields)?;
    seo::check_share_image(input.seo_image_id).await?;
    PageLock::check_save(&page, &user, input.version).await?;
    if input.status == PageStatus::Published {
        content_checks::guard_publishing(draft!(input)).await?;
    }

    // Proposed changes cover the title, slug, excerpt and body; module fields wait for a publisher.
    if user.can(PagePolicy::edits_need_approval, &page).await? {
        return propose(&user, &page, &input).await;
    }

    let published_at = match input.status {
        PageStatus::Published => Some(
            input
                .published_at
                .or(page.published_at)
                .unwrap_or_else(|| laravel::now().timestamp()),
        ),
        PageStatus::Draft => None,
    };

    PageRevision::snapshot(&page, Some(user.id)).await?;

    let was = page.status;
    update!(page { published_at, ..&input }).await?;
    page.tags().sync(tags::ids_for(&input.tags).await?).await?;
    page_fields::save(page.id, &fields).await?;
    content_cache::changed().await?;

    let event = match (was, page.status) {
        (PageStatus::Draft, PageStatus::Published) => "page.published",
        (PageStatus::Published, PageStatus::Draft) => "page.unpublished",
        _ => "page.updated",
    };

    Entry::new(event, format!("Saved page “{}”", page.title))
        .by(user.id)
        .on("page", page.id)
        .record()
        .await;

    announce(&page, &user, false).await;
    inertia::flash("toast", "Page saved.")?;

    Ok(redirect!(edit, &page))
}

/// The checks' view of a saved page or entry.
pub fn saved_draft(page: &CmsPage) -> Draft {
    draft!(page)
}

/// Changes waiting for approval, with who proposed them.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[derive(TS)]
#[ts(export)]
struct PendingChange {
    #[serde(flatten)]
    change: PageChange,
    author_name: Option<String>,
}

async fn pending_changes(page: &CmsPage) -> laravel::Result<Vec<PendingChange>> {
    let mut pending = Vec::new();

    for change in PageChange::of(page).await? {
        let author_name = match change.user_id {
            Some(id) => User::find(id).await?.map(|author| author.name),
            None => None,
        };
        pending.push(PendingChange { change, author_name });
    }

    Ok(pending)
}

/// A live page edited by someone who can't publish: the edits wait for a publisher's approval.
async fn propose(user: &User, page: &CmsPage, input: &EditPage) -> laravel::Result<Redirect> {
    PageChange::propose(
        page,
        "",
        user.id,
        Proposal {
            title: &input.title,
            slug: &input.slug,
            excerpt: input.excerpt.clone(),
            body: &input.body,
        },
    )
    .await?;

    Entry::new(
        "page.changes_proposed",
        format!("Sent changes to “{}” for approval", page.title),
    )
    .by(user.id)
    .on("page", page.id)
    .record()
    .await;

    announce(page, user, true).await;
    inertia::flash("toast", "Your changes were sent for approval.")?;

    Ok(redirect!(edit, page))
}

/// Tells everyone else with this page's editor open that it changed under them. The tab that saved
/// already shows the result, so it's left out.
async fn announce(page: &CmsPage, user: &User, proposed: bool) {
    let saved = PageSaved {
        page_id: page.id,
        by: user.name.clone(),
        proposed,
    };

    if let Err(error) = laravel::broadcast::event(saved).to_others().await {
        laravel::report(error);
    }
}

/// Moves a page to the trash. It disappears from the site and can be restored for 30 days.
pub async fn destroy(Authenticated(user): Authenticated<User>, mut page: CmsPage) -> laravel::Result<Redirect> {
    only_pages(&page)?;
    user.authorize(PagePolicy::delete, &page).await?;

    update!(page {
        deleted_at: laravel::now()
    })
    .await?;

    Entry::new("page.trashed", format!("Moved page “{}” to the trash", page.title))
        .by(user.id)
        .on("page", page.id)
        .record()
        .await;

    inertia::flash("toast", "Page moved to the trash.")?;

    Ok(redirect!(index))
}

/// The page's own language, and the languages it can be translated into.
/// Pages a page may be put under, with their paths so the form can leave out the page itself and
/// the pages below it.
async fn parents() -> laravel::Result<Vec<serde_json::Value>> {
    Ok(CmsPage::on_site()
        .filter(CmsPage::content_type.eq(content_types::PAGE.key) & CmsPage::deleted_at.is_null())
        .order_by(CmsPage::path.asc())
        .limit(2000)
        .get()
        .await?
        .into_iter()
        .map(|page| json!({ "id": page.id, "title": page.title, "path": page.address() }))
        .collect())
}

fn languages() -> serde_json::Value {
    let config = laravel::config().section::<LocaleConfig>().clone();
    let original = config.content_default();
    let translations: Vec<String> = config
        .supported()
        .into_iter()
        .filter(|locale| *locale != original)
        .collect();

    json!({ "original": original, "translations": translations })
}

/// Escapes `%`, `_` and `\` so user search text matches literally.
pub fn escape_like(text: &str) -> String {
    text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}
