use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

use crate::hooks::SessionSave;
use crate::hooks::fields as page_fields;
use crate::models::{Page as CmsPage, PageChange, PageLock, PagePolicy, PageRevision, PageStatus, PageTranslation};
use crate::support::content_checks::{self, saved_draft};
use crate::support::content_types;
use crate::support::editing::{self, Changes, Saved};
use cms_kernel::events::ContentChanged;
use cms_kernel::http::precognition::Form;
use cms_kernel::models::User;
use cms_kernel::support::queries::escape_like;
use cms_kernel::support::settings;
use ts_rs::TS;

#[laravel::input(fills = CmsPage)]
#[validate(authorize(PagePolicy::create))]
pub struct NewPage {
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
    /// When a published page goes live; empty means now. A later time schedules it.
    published_at: Option<Timestamp>,
    #[validate(max_length(120))]
    seo_title: Option<String>,
    #[validate(max_length(300))]
    seo_description: Option<String>,
    /// Checked to be an image in the library by `page_seo::check_share_image`.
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
    #[validate(bail, required, max_length(255), regex(r"\A[a-z0-9]+(?:-[a-z0-9]+)*\z").message("The slug may only contain lowercase letters, numbers and single dashes."), unique(CmsPage::slug, ignore = route("page"), filter = CmsPage::site_id.eq(cms_kernel::support::sites::current_id())))]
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
    /// Checked to be an image in the library by `page_seo::check_share_image`.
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
    /// The editing session the save comes from (`PageHooks::editing_session`), if the page is shared.
    #[fill(skip)]
    #[serde(default)]
    session: Option<u64>,
    /// Saves even though the session warned that a writer is working in the page.
    #[fill(skip)]
    #[serde(default)]
    publish_anyway: bool,
}

#[laravel::query]
pub struct PageFilters {
    #[default]
    search: String,
    status: Option<PageStatus>,
    /// `scheduled` (published with a time still ahead) or `awaiting` (changes waiting for approval).
    show: Option<String>,
}

pub async fn index(user: Authenticated<User>, Query(filters): Query<PageFilters>) -> laravel::Result<Page> {
    user.authorize(PagePolicy::view_any, ()).await?;

    let mut query =
        CmsPage::on_site().filter(CmsPage::content_type.eq(content_types::PAGE.key) & CmsPage::deleted_at.is_null());

    if let Some(status) = filters.status {
        query = query.filter(CmsPage::status.eq(status));
    }

    query = match filters.show.as_deref() {
        Some("scheduled") => query
            .filter(CmsPage::status.eq(PageStatus::Published) & CmsPage::published_at.gt(laravel::now().timestamp())),
        Some("awaiting") => query.filter(CmsPage::id.is_in(PageChange::query().pluck(PageChange::page_id).await?)),
        _ => query,
    };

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
    let awaiting_approval = async || {
        let waiting = PageChange::query().pluck(PageChange::page_id).await?;
        // Only this site's: the ids of other sites' pages aren't this list's business.
        CmsPage::on_site()
            .filter(CmsPage::id.is_in(waiting))
            .pluck(CmsPage::id)
            .await
    };

    // The list follows other people's edits while it's open (see `ContentChanged`).
    Ok(inertia::render(
        "admin/pages/Index",
        props! {
            pages => inertia::lazy(pages).live(inertia::on(&ContentChanged {})?),
            trashed => inertia::lazy(trashed).live(inertia::on(&ContentChanged {})?),
            "awaitingApproval" => inertia::lazy(awaiting_approval).live(inertia::on(&ContentChanged {})?),
            "filters" => json!({ "search": search, "status": filters.status, "show": filters.show }),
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
    let page = editing::create(&user, &content_types::PAGE, input.into()).await?;
    inertia::flash("toast", "Page created.")?;

    // Translations, the preview link and copies need a saved page: they're in its editor.
    Ok(editor(&page))
}

/// Back to `page`'s editor: the page form, or its type's (`admin::entries`).
pub fn editor(page: &CmsPage) -> Redirect {
    Redirect::to(page.admin_path())
}

/// 404 unless `page` is a page: other content types have their own screens and permissions
/// (`admin::entries`), which these handlers' page-only checks would skip.
pub fn only_pages(page: &CmsPage) -> laravel::Result<()> {
    laravel::abort_unless(content_types::of(page).key == content_types::PAGE.key, 404)
}

pub async fn edit(user: Authenticated<User>, page: CmsPage) -> laravel::Result<Page> {
    only_pages(&page)?;
    user.authorize(PagePolicy::update, &page).await?;

    // A page several people edit at once has a session instead of a lock.
    let session = crate::hooks::editing_session(&page, &user).await?;
    let lock = match session {
        Some(_) => None,
        None => Some(PageLock::claim(&page, &user, false).await?),
    };
    let revisions = PageRevision::latest(page.id, "", 20).await?;
    let translation_revisions = PageRevision::query()
        .filter(PageRevision::page_id.eq(page.id) & PageRevision::locale.ne(""))
        .order_by(PageRevision::id.desc())
        .limit(100)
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
            "seoImage" => crate::support::page_seo::share_image_thumb(page.seo_image_id).await?,
            "panels" => crate::hooks::editor_panels(&page, &user).await?,
            "checks" => content_checks::run(saved_draft(&page)).await?,
            "blockPublishingWithErrors" => settings::current().await?.block_publishing_with_errors,
            page,
            revisions,
            "translationRevisions" => translation_revisions,
            "languages" => languages(),
            "parents" => parents().await?,
            "canPublish" => user.can(PagePolicy::publish, ()).await?,
            "lock" => lock,
            "session" => session,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut page: CmsPage,
    Form(input): Form<EditPage>,
) -> laravel::Result<Redirect> {
    only_pages(&page)?;
    let session = input.session.map(|session| SessionSave {
        session,
        goes_live: input.status == PageStatus::Published,
        publish_anyway: input.publish_anyway,
    });
    let mut version = input.version;
    if let Some(save) = &session
        && let Some(base) = crate::hooks::session_saving(&page, &user, save).await?
    {
        version = Some(base);
    }

    let saved = editing::update(&user, &mut page, input.into(), version).await?;
    if let Some(save) = &session {
        crate::hooks::session_saved(&page, &user, save, matches!(saved, Saved::Proposed)).await?;
    }
    let toast = match saved {
        Saved::Saved => "Page saved.",
        Saved::Proposed => "Your changes were sent for approval.",
    };
    inertia::flash("toast", toast)?;

    Ok(redirect!(edit, &page))
}

/// The checks' view of a saved page or entry.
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

/// Moves a page to the trash. It disappears from the site and can be restored for 30 days.
pub async fn destroy(Authenticated(user): Authenticated<User>, mut page: CmsPage) -> laravel::Result<Redirect> {
    only_pages(&page)?;
    editing::trash(&user, &mut page).await?;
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

pub fn languages() -> serde_json::Value {
    let config = cms_kernel::support::i18n::locales();
    let original = config.content_default();
    let translations: Vec<String> = config
        .supported()
        .into_iter()
        .filter(|locale| *locale != original)
        .collect();

    json!({ "original": original, "translations": translations })
}

impl From<NewPage> for Changes {
    fn from(input: NewPage) -> Self {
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
            parent_id: input.parent_id,
            tags: input.tags,
            fields: input.fields,
        }
    }
}

impl From<EditPage> for Changes {
    fn from(input: EditPage) -> Self {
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
            parent_id: input.parent_id,
            tags: input.tags,
            fields: input.fields,
        }
    }
}
