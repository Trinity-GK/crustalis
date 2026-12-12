use laravel::crypt::Encrypted;
use laravel::model::model;
use laravel::time::Timestamp;

/// An email provider chosen under Admin → Settings → Email (see `support::mail_providers`), for
/// the whole installation: the main one (the lowest `position`) and the backups tried after it, or
/// none while email goes out as `.env` says.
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
    pub position: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
