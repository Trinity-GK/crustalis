//! The pages module's events, besides the model events of its models (`Created<Page>`,
//! `Updated<Page>` and the others).

use laravel::event::Event;

/// A scheduled page or entry went live: its publish time passed, so it's on the site now. Sent by
/// the scheduler (`schedule:work`) once per page; edits and publishing by hand are model events.
#[derive(Event)]
pub struct PageWentLive {
    pub page: crate::models::Page,
}
