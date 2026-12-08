use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use ts_rs::TS;

/// A message sent with the site's contact form (`/contact`), read in the admin inbox.
#[model]
#[derive(TS)]
#[ts(export)]
pub struct ContactMessage {
    pub id: u64,
    pub name: String,
    pub email: String,
    pub message: String,
    pub locale: String,
    #[ts(type = "string | null")]
    pub read_at: Option<Timestamp>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

#[factory(ContactMessage)]
pub struct ContactMessageFactory;

impl ContactMessageFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ContactMessage> {
        create!(ContactMessage {
            name: fake.name(),
            email: fake.unique().email(),
            message: fake.paragraph(),
            locale: "en",
        })
    }
}
