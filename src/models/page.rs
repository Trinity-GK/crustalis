use laravel::auth::{Access, policy};
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::User;
use crate::models::role::Permission;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PageStatus {
    Draft,
    Published,
}

#[model(route_key = "id")]
pub struct Page {
    pub id: u64,
    pub author_id: Option<u64>,
    pub title: String,
    pub slug: String,
    pub excerpt: Option<String>,
    pub body: String,
    #[default]
    pub status: PageStatus,
    pub published_at: Option<Timestamp>,
    /// Set when the page is in the trash; trashed pages are hidden everywhere but the trash.
    pub deleted_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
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
