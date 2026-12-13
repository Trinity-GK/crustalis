//! What the browsers in a session hear, on the page's presence channel (`pages.{id}`), which only
//! people who may edit the page can join.

use laravel::event::Event;

/// Someone changed the document. `update` is the change itself when it's small enough for a
/// broadcast; otherwise each browser fetches what it lacks.
#[derive(Event)]
#[event(broadcast(presence = "pages.{page_id}", immediately))]
pub struct SessionUpdated {
    pub page_id: u64,
    pub session: u64,
    pub update: Option<String>,
}

/// Someone saved from the session: `base` is the version the next save is checked against.
#[derive(Event)]
#[event(broadcast(presence = "pages.{page_id}", immediately))]
pub struct SessionSaved {
    pub page_id: u64,
    pub session: u64,
    pub by: String,
    pub base: String,
    pub proposed: bool,
}

/// The session was discarded or closed: the browsers in it start again from the saved page.
#[derive(Event)]
#[event(broadcast(presence = "pages.{page_id}", immediately))]
pub struct SessionEnded {
    pub page_id: u64,
    pub session: u64,
    pub by: String,
}
