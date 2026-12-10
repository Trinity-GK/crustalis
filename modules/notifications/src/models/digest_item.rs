use laravel::model::model;
use laravel::time::Timestamp;

use cms_kernel::notices;

/// A notice waiting for its reader's daily digest email, for people who chose one email a day.
#[model(table = "notification_digest_items")]
pub struct DigestItem {
    pub id: u64,
    pub user_id: u64,
    /// English with `:placeholders`, translated for the reader when sent.
    pub message: String,
    /// The placeholders' values, as a JSON list of `[name, value]` pairs.
    pub params: String,
    pub url: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl DigestItem {
    pub fn text(&self, locale: &str) -> String {
        let params: Vec<(String, String)> = serde_json::from_str(&self.params).unwrap_or_default();

        notices::render(locale, &self.message, &params)
    }
}
