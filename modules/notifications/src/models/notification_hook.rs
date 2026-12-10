use laravel::crypt::Encrypted;
use laravel::model::model;
use laravel::time::Timestamp;

/// Someone's chat or webhook address, where the kinds they choose on the chat channel are posted.
#[model]
pub struct NotificationHook {
    pub id: u64,
    pub user_id: u64,
    #[serde(skip)]
    pub url: Encrypted<String>,
    pub host: String,
    pub last_status: Option<String>,
    pub last_delivered_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl NotificationHook {
    pub async fn of(user_id: u64) -> laravel::Result<Option<Self>> {
        Self::query().filter(Self::user_id.eq(user_id)).first().await
    }
}
