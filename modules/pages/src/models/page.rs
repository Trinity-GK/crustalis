use laravel::auth::{Access, policy};
use laravel::db::Builder;
use laravel::model::{BelongsToMany, Changes, Draft, Faker, Hooks, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::search::Searchable;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::models::Tag;
use crate::support::content_types::{self, Action};
use cms_kernel::models::User;
use cms_kernel::support::sites;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PageStatus {
    Draft,
    Published,
}

#[model(route_key = "id", searchable, hooks)]
#[derive(TS)]
#[ts(export, rename = "CmsPage")]
pub struct Page {
    pub id: u64,
    /// The site it belongs to (docs/multi-site.md); set from the current site when created.
    #[default]
    #[search(filterable)]
    pub site_id: u64,
    pub author_id: Option<u64>,
    /// The key of its type in `support::content_types`, like `page` or `post`.
    #[default]
    pub content_type: String,
    /// The type's own fields as a JSON object, checked against its schema when saved.
    pub fields: Option<String>,
    /// The page this one sits under, if any.
    pub parent_id: Option<u64>,
    #[search(weight = 3)]
    pub title: String,
    pub slug: String,
    /// The address below `/pages/`: the parents' slugs and this one's (see `page_paths`).
    #[default]
    pub path: String,
    #[search(weight = 2)]
    pub excerpt: Option<String>,
    #[search]
    pub body: String,
    #[default]
    pub status: PageStatus,
    /// Search and sharing overrides; each falls back when empty (see `support::seo`).
    pub seo_title: Option<String>,
    pub seo_description: Option<String>,
    /// A library image shown in link previews instead of the generated card.
    pub seo_image_id: Option<u64>,
    /// Hidden from search engines: `noindex` in the head, left out of the sitemap.
    #[default]
    pub noindex: bool,
    #[ts(type = "string | null")]
    #[search(filterable)]
    pub published_at: Option<Timestamp>,
    /// Set when the page is in the trash; trashed pages are hidden everywhere but the trash.
    #[ts(type = "string | null")]
    pub deleted_at: Option<Timestamp>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,

    #[belongs_to_many]
    #[ts(skip)]
    pub tags: BelongsToMany<Tag>,
}

/// Site search (`/search`) finds live pages only: drafts and the trash never show up.
impl Searchable for Page {
    fn indexed(query: Builder<Self>) -> Builder<Self> {
        query.filter(Self::status.eq(PageStatus::Published) & Self::deleted_at.is_null())
    }
}

/// The write side of site isolation: a page is created on the current site, and a page of another
/// site can't be changed or deleted, whatever the handler did.
impl Hooks for Page {
    async fn creating(page: &mut Draft<Self>) -> laravel::Result<()> {
        if page.get(Page::site_id).is_none_or(|site| *site == 0) {
            page.set(Page::site_id, sites::current_id());
        }
        Ok(())
    }

    async fn updating(&mut self, _changes: &Changes<Self>) -> laravel::Result<()> {
        sites::ensure_writable(self.site_id)
    }

    async fn deleting(&self) -> laravel::Result<()> {
        sites::ensure_writable(self.site_id)
    }
}

/// Days a page stays in the trash before it's deleted for good.
pub const TRASH_DAYS: i64 = 30;

impl Page {
    /// Deletes the current site's pages that have been in the trash for longer than [`TRASH_DAYS`].
    pub async fn purge_trash() -> laravel::Result<u64> {
        let cutoff = laravel::now().minus(TRASH_DAYS.days()).timestamp();

        Page::on_site()
            .filter(Page::deleted_at.is_not_null() & Page::deleted_at.lt(cutoff))
            .delete()
            .await
    }

    /// Every page query starts here: the current site's pages only. Never `Page::query()`.
    pub fn on_site() -> Builder<Self> {
        Self::query().filter(Self::site_id.eq(sites::current_id()))
    }

    pub fn is_published(&self) -> bool {
        self.status == PageStatus::Published
    }

    /// Published, out of the trash, and its publish time has come: what visitors may see.
    pub fn is_live(&self) -> bool {
        self.is_published() && !self.is_trashed() && self.published_at.is_none_or(|at| at <= laravel::now().timestamp())
    }

    /// Published but waiting for its publish time.
    pub fn is_scheduled(&self) -> bool {
        self.is_published() && !self.is_live() && !self.is_trashed()
    }

    /// The address below `/pages/`. A page just created may not have its stored path yet.
    pub fn address(&self) -> &str {
        if self.path.is_empty() { &self.slug } else { &self.path }
    }

    /// Where this item lives in `locale`, given its address there (a translation has its own).
    pub fn url_in(&self, locale: &str, address: &str) -> String {
        content_types::of(self).path(locale, address)
    }

    /// Where staff edit this item: the page editor, or its content type's.
    pub fn admin_path(&self) -> String {
        match self.content_type.as_str() {
            key if key == content_types::PAGE.key => format!("/admin/pages/{}/edit", self.id),
            key => format!("/admin/content/{key}/{}/edit", self.id),
        }
    }

    pub fn is_trashed(&self) -> bool {
        self.deleted_at.is_some()
    }

    /// Pages visible on the public site: published, not in the trash, and due.
    pub fn live() -> laravel::db::Builder<Self> {
        Self::on_site().filter(
            Self::status.eq(PageStatus::Published)
                & Self::deleted_at.is_null()
                & Self::published_at.le(laravel::now().timestamp()),
        )
    }

    /// Whether a scheduled page went live after `since`. Pages cached for visitors (lists, menus,
    /// the sitemap) were built before then, so they need rebuilding.
    pub async fn went_live_since(since: Timestamp) -> laravel::Result<Vec<Self>> {
        Self::live().filter(Self::published_at.gt(since)).get().await
    }
}

pub struct PagePolicy;

#[policy]
impl PagePolicy {
    pub async fn view(user: Option<&User>, page: &Page) -> laravel::Result<Access> {
        if page.is_trashed() || !sites::is_current(page.site_id) {
            return Ok(Access::deny_as_not_found());
        }

        if page.is_live() {
            return Ok(Access::allow());
        }

        match user {
            Some(user) if content_types::of(page).allows(user, Action::View).await? => Ok(Access::allow()),
            _ => Ok(Access::deny_as_not_found()),
        }
    }

    pub async fn view_any(user: &User) -> laravel::Result<bool> {
        user.can_do(crate::permissions::PAGES_VIEW).await
    }

    pub async fn create(user: &User) -> laravel::Result<bool> {
        user.can_do(crate::permissions::PAGES_CREATE).await
    }

    pub async fn update(user: &User, page: &Page) -> laravel::Result<Access> {
        if page.is_trashed() || !sites::is_current(page.site_id) {
            return Ok(Access::deny_as_not_found());
        }

        Ok(match content_types::of(page).allows(user, Action::Edit).await? {
            true => Access::allow(),
            false => Access::deny("This action is unauthorized."),
        })
    }

    /// Saving a translation: as [`update`](Self::update), except that only pages have the approval
    /// workflow, so someone whose edits to a live item of another type would wait for approval is
    /// refused (`editing::refuse_unapprovable`).
    pub async fn translate(user: &User, page: &Page) -> laravel::Result<Access> {
        let access = Self::update(user, page).await?;
        if !access.allowed() {
            return Ok(access);
        }

        let unapprovable =
            content_types::of(page).key != content_types::PAGE.key && Self::edits_need_approval(user, page).await?;

        Ok(match unapprovable {
            true => Access::deny("This action is unauthorized."),
            false => Access::allow(),
        })
    }

    pub async fn publish(user: &User) -> laravel::Result<bool> {
        user.can_do(crate::permissions::PAGES_PUBLISH).await
    }

    /// Whether `user`'s edits to `page` wait for approval instead of going live: the page is
    /// published and they can't publish.
    pub async fn edits_need_approval(user: &User, page: &Page) -> laravel::Result<bool> {
        Ok(page.is_published() && !content_types::of(page).allows(user, Action::Publish).await?)
    }

    pub async fn delete(user: &User, page: &Page) -> laravel::Result<bool> {
        content_types::of(page).allows(user, Action::Delete).await
    }
}

#[factory(Page)]
pub struct PageFactory;

impl PageFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Page> {
        create!(Page {
            title: fake.sentence(),
            slug: fake.unique().slug(),
            body: fake.paragraph(),
        })
    }

    pub fn published(self) -> Self {
        self.state(|page, _| page.status(PageStatus::Published).published_at(laravel::now()))
    }

    pub fn post(self) -> Self {
        self.state(|page, _| page.content_type("post"))
    }

    pub fn trashed(self) -> Self {
        self.state(|page, _| page.deleted_at(laravel::now()))
    }
}
