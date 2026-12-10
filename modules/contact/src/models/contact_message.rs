use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use ts_rs::TS;

/// A message sent with the site's contact form (`/contact`) or another form (the forms module),
/// read in the admin inbox.
#[model(hooks)]
#[derive(TS)]
#[ts(export)]
pub struct ContactMessage {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub name: String,
    pub email: String,
    pub message: String,
    pub locale: String,
    /// The form that sent it, when it isn't the contact form.
    pub form: Option<String>,
    /// The form's answers, a JSON list of `{ "label": …, "value": … }`.
    pub fields: Option<String>,
    #[ts(type = "string | null")]
    pub read_at: Option<Timestamp>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(ContactMessage);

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
