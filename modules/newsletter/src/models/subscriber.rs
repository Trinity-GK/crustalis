use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use ts_rs::TS;

/// Someone who signed up for the newsletter. They get campaigns once they confirm (double opt-in),
/// in their language, until they unsubscribe. The consent record (when, and where they signed up)
/// is kept with them.
#[model(table = "newsletter_subscribers", hooks)]
#[derive(TS)]
#[ts(export, rename = "NewsletterSubscriber")]
pub struct Subscriber {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub email: String,
    pub locale: String,
    #[default]
    /// `pending` until the confirmation link is opened, then `confirmed`, or `unsubscribed`.
    pub status: String,
    /// The secret in the confirmation and unsubscribe links.
    #[serde(skip)]
    pub token: String,
    /// Where they gave consent: the sign-up page, a page's block, or `import`.
    pub source: String,
    #[default]
    /// `double` when the address was proved before campaigns went to it, `single` when the site
    /// took sign-ups without that (Settings → Newsletter).
    pub opt_in: String,
    #[ts(type = "string")]
    pub consented_at: Timestamp,
    #[ts(type = "string | null")]
    pub confirmed_at: Option<Timestamp>,
    #[ts(type = "string | null")]
    pub unsubscribed_at: Option<Timestamp>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Pending,
    Confirmed,
    Unsubscribed,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Confirmed => "confirmed",
            Self::Unsubscribed => "unsubscribed",
        }
    }
}

impl Subscriber {
    pub fn has_status(&self, status: Status) -> bool {
        self.status == status.as_str()
    }

    pub fn new_token() -> String {
        laravel::str::random(48)
    }
}

cms_kernel::site_owned!(Subscriber);

#[factory(Subscriber)]
pub struct SubscriberFactory;

impl SubscriberFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Subscriber> {
        create!(Subscriber {
            email: fake.unique().email(),
            locale: "en",
            status: "confirmed",
            token: Subscriber::new_token(),
            source: "/newsletter",
            consented_at: laravel::now().timestamp(),
            confirmed_at: Some(laravel::now().timestamp()),
        })
    }
}
