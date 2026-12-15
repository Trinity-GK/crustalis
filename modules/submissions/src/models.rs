//! What staff open to members (`SubmissionType`), the entries members write (`Submission`, whose
//! item is a `pages` row) and the pictures they upload for them (`SubmissionPicture`).

use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use cms_module_media::models::Media;
use cms_module_pages::models::Page;

/// Where an entry stands for its member and staff.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "SubmissionState")]
pub enum State {
    /// Saved by its member, not sent yet.
    Draft,
    /// Sent, waiting for staff to approve it.
    Waiting,
    /// On the site.
    Live,
    /// Staff sent it back, or took it down after a report, with the reason in `reason`.
    Returned,
}

impl State {
    /// Still being worked on or waiting: counted against a member's open entries (SUBMIT-4).
    pub const OPEN: [State; 3] = [State::Draft, State::Waiting, State::Returned];

    pub fn as_str(self) -> &'static str {
        match self {
            State::Draft => "draft",
            State::Waiting => "waiting",
            State::Live => "live",
            State::Returned => "returned",
        }
    }
}

#[model(table = "submission_types", hooks)]
pub struct SubmissionType {
    pub id: u64,
    #[default]
    pub site_id: u64,
    /// The content type's key, such as `recipe`.
    pub content_type: String,
    /// Members may post entries of it.
    #[default]
    pub open: bool,
    /// Entries wait for staff before they go live.
    pub review: bool,
    /// Entries a member may start a day.
    pub per_day: i32,
    /// Drafts, waiting and sent-back entries a member may have at once.
    pub open_limit: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(SubmissionType);

impl SubmissionType {
    pub const PER_DAY: i32 = 5;
    pub const OPEN_LIMIT: i32 = 10;

    /// The settings for the content type `key` on this site, if staff saved any.
    pub async fn of(key: &str) -> laravel::Result<Option<Self>> {
        Self::on_site().filter(Self::content_type.eq(key)).first().await
    }

    /// The content types open to members on this site.
    pub async fn opened() -> laravel::Result<Vec<Self>> {
        Self::on_site().filter(Self::open.eq(true)).get().await
    }
}

#[model(table = "submissions", hooks)]
pub struct Submission {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub page_id: u64,
    pub user_id: u64,
    pub content_type: String,
    pub state: State,
    /// Why staff sent it back or took it down: shown to its member.
    #[default]
    pub reason: Option<String>,
    /// When its member last sent it.
    #[default]
    pub sent_at: Option<Timestamp>,
    #[default]
    pub decided_at: Option<Timestamp>,
    #[default]
    pub decided_by: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(Submission);

impl Submission {
    /// `user`'s entry `id` on this site, with its item; `None` for anyone else's (SUBMIT-1).
    pub async fn owned(user_id: u64, id: u64) -> laravel::Result<Option<(Self, Page)>> {
        let Some(submission) = Self::on_site()
            .filter(Self::id.eq(id))
            .filter(Self::user_id.eq(user_id))
            .first()
            .await?
        else {
            return Ok(None);
        };
        let page = Page::on_site().find(submission.page_id).await?;
        Ok(page.map(|page| (submission, page)))
    }

    /// Entry `id` on this site with its item, both locked until the transaction ends: staff deciding
    /// and its member saving take turns, so neither acts on what the other is changing.
    pub async fn locked(id: u64) -> laravel::Result<Option<(Self, Page)>> {
        let Some(submission) = Self::on_site()
            .filter(Self::id.eq(id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(None);
        };
        let page = Page::on_site()
            .filter(Page::id.eq(submission.page_id))
            .lock_for_update()
            .first()
            .await?;
        Ok(page.map(|page| (submission, page)))
    }

    /// The entry whose item is `page_id`.
    pub async fn of_page(page_id: u64) -> laravel::Result<Option<Self>> {
        Self::on_site().filter(Self::page_id.eq(page_id)).first().await
    }
}

#[model(table = "submission_pictures", hooks)]
pub struct SubmissionPicture {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub user_id: u64,
    pub media_id: u64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(SubmissionPicture);

impl SubmissionPicture {
    /// The library files `user_id` uploaded for their entries on this site, newest first.
    pub async fn of(user_id: u64) -> laravel::Result<Vec<Media>> {
        let ids: Vec<u64> = Self::on_site()
            .filter(Self::user_id.eq(user_id))
            .get()
            .await?
            .into_iter()
            .map(|picture| picture.media_id)
            .collect();
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        Media::query()
            .filter(Media::id.is_in(ids))
            .order_by(Media::id.desc())
            .get()
            .await
    }
}
