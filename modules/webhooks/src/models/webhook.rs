use laravel::crypt::Encrypted;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use ts_rs::TS;

/// An address told about content changes: each page created, updated, deleted or going live is
/// POSTed there as signed JSON (see `crate::delivery`).
#[model(hooks)]
#[derive(TS)]
#[ts(export)]
pub struct Webhook {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub name: String,
    pub url: String,
    #[serde(skip)]
    #[ts(skip)]
    pub secret: Encrypted<String>,
    pub active: bool,
    /// The outcome of the latest delivery attempt: an HTTP status or why it couldn't be sent.
    pub last_status: Option<String>,
    #[ts(type = "string | null")]
    pub last_delivered_at: Option<Timestamp>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

impl Webhook {
    pub fn new_secret() -> String {
        format!("whsec_{}", laravel::str::random(40))
    }
}

cms_kernel::site_owned!(Webhook);

#[factory(Webhook)]
pub struct WebhookFactory;

impl WebhookFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Webhook> {
        create!(Webhook {
            name: fake.word(),
            url: "https://hooks.example.com/cms",
            secret: Webhook::new_secret(),
            active: true,
        })
    }
}
