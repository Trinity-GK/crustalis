use laravel::model::model;
use laravel::time::Timestamp;

/// Someone's choice for one kind of notice on one channel (`in_app` or `mail`). Without a row, the
/// kind's default applies.
#[model]
pub struct NotificationChoice {
    pub id: u64,
    pub user_id: u64,
    pub kind: String,
    pub channel: String,
    pub enabled: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
