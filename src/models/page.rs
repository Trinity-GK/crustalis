use laravel::auth::{Access, policy};
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::User;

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
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Page {
    pub fn is_published(&self) -> bool {
        self.status == PageStatus::Published
    }
}

pub struct PagePolicy;

#[policy]
impl PagePolicy {
    pub fn view(user: Option<&User>, page: &Page) -> Access {
        if page.is_published() || user.is_some_and(User::is_staff) {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        }
    }

    pub fn view_any(user: &User) -> bool {
        user.is_staff()
    }

    pub fn create(user: &User) -> bool {
        user.is_staff()
    }

    pub fn update(user: &User, _page: &Page) -> bool {
        user.is_staff()
    }

    pub fn delete(user: &User, _page: &Page) -> bool {
        user.is_staff()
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
}
