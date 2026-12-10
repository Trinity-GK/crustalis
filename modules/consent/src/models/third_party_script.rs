use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use ts_rs::TS;

/// A script from another service (analytics, ads) that the public site loads only for visitors who
/// agreed to its category in the consent banner (see `support::consent`).
#[model(hooks)]
#[derive(TS)]
#[ts(export)]
pub struct ThirdPartyScript {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub name: String,
    pub url: String,
    /// `analytics` or `marketing`.
    pub category: String,
    /// Space-separated https origins the script sends data to, besides its own.
    pub connect_origins: String,
    pub active: bool,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(ThirdPartyScript);

pub const CATEGORIES: [&str; 2] = ["analytics", "marketing"];

#[factory(ThirdPartyScript)]
pub struct ThirdPartyScriptFactory;

impl ThirdPartyScriptFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<ThirdPartyScript> {
        create!(ThirdPartyScript {
            name: "Analytics",
            url: "https://stats.example.com/script.js",
            category: "analytics",
            connect_origins: "",
            active: true,
        })
    }
}

/// What a visitor chose in the consent banner, kept so the site can show it was asked. The visitor
/// is a random ID from their consent cookie: no account, IP address or browser details.
#[model]
pub struct ConsentRecord {
    pub id: u64,
    pub visitor: String,
    pub analytics: bool,
    pub marketing: bool,
    pub version: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
