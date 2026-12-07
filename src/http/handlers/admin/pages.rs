use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::http::precognition::Form;
use crate::models::{Page as CmsPage, PagePolicy, PageRevision, PageStatus, PageTranslation, User};
use crate::support::audit::Entry;
use crate::support::i18n::LocaleConfig;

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
}

#[laravel::query]
pub struct PageFilters {
    #[default]
    search: String,
    status: Option<PageStatus>,
}

pub async fn index(user: Authenticated<User>, Query(filters): Query<PageFilters>) -> laravel::Result<Page> {
    user.authorize(PagePolicy::view_any, ()).await?;

    let mut query = CmsPage::query().filter(CmsPage::deleted_at.is_null());

    if let Some(status) = filters.status {
        query = query.filter(CmsPage::status.eq(status));
    }

    let search = filters.search.trim().to_owned();
    if !search.is_empty() {
        let pattern = format!("%{}%", escape_like(&search));
        query = query.filter(CmsPage::title.like(pattern.clone()) | CmsPage::slug.like(pattern));
    }

    let pages = query
        .order_by(CmsPage::updated_at.desc())
        .order_by(CmsPage::id.desc())
        .paginate(20)
        .await?
        .with_query_string();

    let trashed = CmsPage::query()
        .filter(CmsPage::deleted_at.is_not_null())
        .count()
        .await?;

    Ok(inertia::render(
        "admin/pages/Index",
        props! {
            pages,
            trashed,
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
            "revisions" => Vec::<PageRevision>::new(),
            "translations" => Vec::<PageTranslation>::new(),
            "languages" => languages(),
            "canPublish" => user.can(PagePolicy::publish, ()).await?,
        },
    ))
}

pub async fn store(Authenticated(user): Authenticated<User>, Form(input): Form<NewPage>) -> laravel::Result<Redirect> {
    if input.status == PageStatus::Published && !user.can(PagePolicy::publish, ()).await? {
        invalid!(status => "Your role can't publish pages. Save it as a draft for an editor to publish.");
    }

    let published_at = (input.status == PageStatus::Published).then(|| laravel::now().timestamp());

    let page = create!(CmsPage {
        author_id: user.id,
        published_at,
        ..input
    })
    .await?;

    Entry::new("page.created", format!("Created page “{}”", page.title))
        .by(user.id)
        .on("page", page.id)
        .with(json!({ "status": page.status }))
        .record()
        .await;

    inertia::flash("toast", "Page created.")?;

    Ok(redirect!(index))
}

pub async fn edit(user: Authenticated<User>, page: CmsPage) -> laravel::Result<Page> {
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
            page,
            revisions,
            "languages" => languages(),
            "canPublish" => user.can(PagePolicy::publish, ()).await?,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut page: CmsPage,
    Form(input): Form<EditPage>,
) -> laravel::Result<Redirect> {
    if input.status != page.status && !user.can(PagePolicy::publish, ()).await? {
        invalid!(status => "Your role can't publish or unpublish pages.");
    }

    let published_at = match input.status {
        PageStatus::Published => Some(page.published_at.unwrap_or_else(|| laravel::now().timestamp())),
        PageStatus::Draft => None,
    };

    PageRevision::snapshot(&page, Some(user.id)).await?;

    let was = page.status;
    update!(page { published_at, ..input }).await?;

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

    inertia::flash("toast", "Page saved.")?;

    Ok(redirect!(edit, &page))
}

/// Moves a page to the trash. It disappears from the site and can be restored for 30 days.
pub async fn destroy(Authenticated(user): Authenticated<User>, mut page: CmsPage) -> laravel::Result<Redirect> {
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
