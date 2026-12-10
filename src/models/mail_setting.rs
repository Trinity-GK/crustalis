use laravel::crypt::Encrypted;
use laravel::model::model;
use laravel::time::Timestamp;

/// The email provider chosen under Admin → Settings → Email (see `support::mail_providers`): one
/// row for the whole installation, or none while email goes out as `.env` says.
#[model]
pub struct MailSetting {
    pub id: u64,
    pub provider: String,
    pub from_address: String,
    pub from_name: String,
    pub domain: String,
    pub region: String,
    pub host: String,
    pub port: i64,
    pub encryption: String,
    pub username: String,
    #[serde(skip)]
    pub secret: Option<Encrypted<String>>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
