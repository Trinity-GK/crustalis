use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::http::precognition::Form;
use crate::models::{Page as CmsPage, PagePolicy, PageStatus, User};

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

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(PagePolicy::view_any, ()).await?;

    let pages = CmsPage::query()
        .order_by(CmsPage::updated_at.desc())
        .order_by(CmsPage::id.desc())
        .paginate(20)
        .await?;

    Ok(inertia::render("admin/pages/Index", props! { pages }))
}

pub async fn create(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(PagePolicy::create, ()).await?;

    Ok(inertia::render(
        "admin/pages/Form",
        props! { "page" => None::<CmsPage> },
    ))
}

pub async fn store(Authenticated(user): Authenticated<User>, Form(input): Form<NewPage>) -> laravel::Result<Redirect> {
    let published_at = (input.status == PageStatus::Published).then(|| laravel::now().timestamp());

    create!(CmsPage {
        author_id: user.id,
        published_at,
        ..input
    })
    .await?;

    inertia::flash("toast", "Page created.")?;

    Ok(redirect!(index))
}

pub async fn edit(user: Authenticated<User>, page: CmsPage) -> laravel::Result<Page> {
    user.authorize(PagePolicy::update, &page).await?;

    Ok(inertia::render("admin/pages/Form", props! { page }))
}

pub async fn update(mut page: CmsPage, Form(input): Form<EditPage>) -> laravel::Result<Redirect> {
    let published_at = match input.status {
        PageStatus::Published => Some(page.published_at.unwrap_or_else(|| laravel::now().timestamp())),
        PageStatus::Draft => None,
    };

    update!(page { published_at, ..input }).await?;

    inertia::flash("toast", "Page saved.")?;

    Ok(redirect!(edit, &page))
}

pub async fn destroy(user: Authenticated<User>, page: CmsPage) -> laravel::Result<Redirect> {
    user.authorize(PagePolicy::delete, &page).await?;

    page.delete().await?;

    inertia::flash("toast", "Page deleted.")?;

    Ok(redirect!(index))
}
