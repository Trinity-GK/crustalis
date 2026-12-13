use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use ts_rs::TS;

/// Someone signed up for one date of an event. While the date has room they're `going`; after
/// that they're `waiting`, and the first one waiting moves up when someone going cancels.
#[model(hooks)]
#[derive(TS)]
#[ts(export, rename = "EventSignUp")]
pub struct EventSignup {
    pub id: u64,
    #[default]
    pub site_id: u64,
    /// The event, a page of the `event` content type.
    pub page_id: u64,
    /// When the date they signed up for starts.
    #[ts(type = "string")]
    pub starts_at: Timestamp,
    pub name: String,
    pub email: String,
    pub locale: String,
    /// `going` or `waiting`.
    pub status: String,
    #[serde(skip)]
    #[ts(skip)]
    pub token: String,
    #[ts(type = "string | null")]
    pub reminded_at: Option<Timestamp>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

impl EventSignup {
    pub fn new_token() -> String {
        laravel::str::random(48)
    }
}

cms_kernel::site_owned!(EventSignup);

pub const GOING: &str = "going";
pub const WAITING: &str = "waiting";

#[factory(EventSignup)]
pub struct EventSignupFactory;

impl EventSignupFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<EventSignup> {
        create!(EventSignup {
            page_id: 0u64,
            starts_at: laravel::now(),
            name: fake.name(),
            email: fake.unique().email(),
            locale: "en",
            status: GOING,
            token: EventSignup::new_token(),
        })
    }
}
