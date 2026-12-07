use laravel::auth::{Access, policy};
use laravel::db::Builder;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::search::Searchable;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::models::User;
use crate::models::role::Permission;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PageStatus {
    Draft,
    Published,
}

#[model(route_key = "id", searchable)]
#[derive(TS)]
#[ts(export, rename = "CmsPage")]
pub struct Page {
    pub id: u64,
    pub author_id: Option<u64>,
    #[search(weight = 3)]
    pub title: String,
    pub slug: String,
    #[search(weight = 2)]
    pub excerpt: Option<String>,
    #[search]
    pub body: String,
    #[default]
    pub status: PageStatus,
    #[ts(type = "string | null")]
    pub published_at: Option<Timestamp>,
    /// Set when the page is in the trash; trashed pages are hidden everywhere but the trash.
    #[ts(type = "string | null")]
    pub deleted_at: Option<Timestamp>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

/// Site search (`/search`) finds live pages only: drafts and the trash never show up.
impl Searchable for Page {
    fn indexed(query: Builder<Self>) -> Builder<Self> {
        query.filter(Self::status.eq(PageStatus::Published) & Self::deleted_at.is_null())
    }
}

impl Page {
    pub fn is_published(&self) -> bool {
        self.status == PageStatus::Published
    }

    pub fn is_trashed(&self) -> bool {
        self.deleted_at.is_some()
    }

    /// Pages visible on the public site: published and not in the trash.
    pub fn live() -> laravel::db::Builder<Self> {
        Self::query().filter(Self::status.eq(PageStatus::Published) & Self::deleted_at.is_null())
    }
}

pub struct PagePolicy;

#[policy]
impl PagePolicy {
    pub async fn view(user: Option<&User>, page: &Page) -> laravel::Result<Access> {
        if page.is_trashed() {
            return Ok(Access::deny_as_not_found());
        }

        if page.is_published() {
            return Ok(Access::allow());
        }

        match user {
            Some(user) if user.can_do(Permission::PagesView).await? => Ok(Access::allow()),
            _ => Ok(Access::deny_as_not_found()),
        }
    }

    pub async fn view_any(user: &User) -> laravel::Result<bool> {
        user.can_do(Permission::PagesView).await
    }

    pub async fn create(user: &User) -> laravel::Result<bool> {
        user.can_do(Permission::PagesCreate).await
    }

    pub async fn update(user: &User, page: &Page) -> laravel::Result<Access> {
        if page.is_trashed() {
            return Ok(Access::deny_as_not_found());
        }

        Ok(match user.can_do(Permission::PagesEdit).await? {
            true => Access::allow(),
            false => Access::deny("This action is unauthorized."),
        })
    }

    pub async fn publish(user: &User) -> laravel::Result<bool> {
        user.can_do(Permission::PagesPublish).await
    }

    /// Whether `user`'s edits to `page` wait for approval instead of going live: the page is
    /// published and they can't publish.
    pub async fn edits_need_approval(user: &User, page: &Page) -> laravel::Result<bool> {
        Ok(page.is_published() && !user.can_do(Permission::PagesPublish).await?)
    }

    pub async fn delete(user: &User, _page: &Page) -> laravel::Result<bool> {
        user.can_do(Permission::PagesDelete).await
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

    pub fn trashed(self) -> Self {
        self.state(|page, _| page.deleted_at(laravel::now()))
    }
}
