use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::Serialize;
use ts_rs::TS;

use cms_kernel::notices;

/// A notice as one person's in-app notification: the bell in the admin and Admin → Notifications.
#[model]
pub struct Notification {
    pub id: u64,
    pub user_id: u64,
    /// The notice's kind, such as `comments.new`.
    pub kind: String,
    /// English with `:placeholders`, translated for the reader when shown.
    pub message: String,
    /// The placeholders' values, as a JSON list of `[name, value]` pairs.
    pub params: String,
    pub url: Option<String>,
    pub read_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A notification as the admin shows it, in the reader's language.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct NotificationView {
    pub id: u64,
    pub kind: String,
    pub text: String,
    pub url: Option<String>,
    pub read: bool,
    #[ts(type = "string")]
    pub created_at: Timestamp,
}

impl Notification {
    pub fn view(&self, locale: &str) -> NotificationView {
        let params: Vec<(String, String)> = serde_json::from_str(&self.params).unwrap_or_default();

        NotificationView {
            id: self.id,
            kind: self.kind.clone(),
            text: notices::render(locale, &self.message, &params),
            url: self.url.clone(),
            read: self.read_at.is_some(),
            created_at: self.created_at,
        }
    }
}

#[factory(Notification)]
pub struct NotificationFactory;

impl NotificationFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Notification> {
        create!(Notification {
            user_id: 0u64,
            kind: "pages.change_proposed",
            message: "A change to “:title” waits for review",
            params: r#"[["title","About us"]]"#,
            url: Some("/admin/pages/1/edit".to_owned()),
        })
    }
}
