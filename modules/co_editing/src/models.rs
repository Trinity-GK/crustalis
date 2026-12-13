//! Shared editing sessions: one Yjs document per page and language, the updates people send to it,
//! and who changed it since the last save.

use laravel::model::model;
use laravel::time::Timestamp;

/// One page's shared document (the original language's: `locale` is empty). `state` holds the
/// merged updates; those sent since wait in [`Change`] until [`Session::compact`] merges them.
#[model(table = "co_editing_sessions")]
pub struct Session {
    pub id: u64,
    pub page_id: u64,
    #[default]
    pub locale: String,
    /// The page's `updated_at` the document started from, or was last saved as. A save from the
    /// session is checked against it, so a change made some other way since is never overwritten.
    pub base: Timestamp,
    pub state: Vec<u8>,
    /// The first browser has sent the document as it starts, made from the saved page.
    pub seeded: bool,
    pub seeding_by: Option<u64>,
    pub seeding_at: Option<Timestamp>,
    pub created_at: Timestamp,
    /// When someone last changed the document.
    pub updated_at: Timestamp,
}

/// An update to a session's document as it came, with who sent it.
#[model(table = "co_editing_updates")]
pub struct Change {
    pub id: u64,
    pub session_id: u64,
    pub user_id: Option<u64>,
    pub data: Vec<u8>,
    pub created_at: Timestamp,
}

/// Someone who changed a session's document since the last save, or a writer whose changes aren't
/// live yet.
#[model(table = "co_editing_authors")]
pub struct Author {
    pub id: u64,
    pub session_id: u64,
    pub user_id: u64,
    /// Their role can't publish pages, so their changes need a save that goes live.
    pub writer: bool,
    /// They changed the document since the last save from the session.
    pub unsaved: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
