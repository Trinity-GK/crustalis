use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::modules::comments::markdown;

/// A comment under a page (a post, usually), or a reply to one: replies go one level deep. It's
/// shown once approved, by a moderator or automatically for someone already approved before.
#[model]
#[derive(TS)]
#[ts(export)]
pub struct Comment {
    pub id: u64,
    pub page_id: u64,
    /// The comment this replies to; always a top-level one.
    pub parent_id: Option<u64>,
    /// The signed-in author; guests have none.
    pub user_id: Option<u64>,
    pub name: String,
    pub email: String,
    /// What they wrote: a small subset of Markdown, rendered by [`markdown::render`].
    pub body: String,
    /// `pending`, `approved` or `spam`.
    #[default]
    pub status: String,
    pub locale: String,
    #[ts(type = "string | null")]
    pub approved_at: Option<Timestamp>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Pending,
    Approved,
    Spam,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Approved => "approved",
            Self::Spam => "spam",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [Self::Pending, Self::Approved, Self::Spam]
            .into_iter()
            .find(|status| status.as_str() == value)
    }
}

/// A comment as the site shows it: no email address.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CommentView {
    pub id: u64,
    pub parent_id: Option<u64>,
    pub name: String,
    pub html: String,
    pub created_at: String,
}

impl Comment {
    pub fn has_status(&self, status: Status) -> bool {
        self.status == status.as_str()
    }

    pub fn view(&self) -> CommentView {
        CommentView {
            id: self.id,
            parent_id: self.parent_id,
            name: self.name.clone(),
            html: markdown::render(&self.body),
            created_at: self.created_at.to_string(),
        }
    }
}

#[factory(Comment)]
pub struct CommentFactory;

impl CommentFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Comment> {
        create!(Comment {
            page_id: 0u64,
            name: fake.name(),
            email: fake.unique().email(),
            body: "Great post, *thanks*.",
            status: "approved",
            locale: "en",
        })
    }
}
