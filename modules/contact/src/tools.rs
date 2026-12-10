//! The assistant's view of Admin → Messages. It only reads: listing a message doesn't mark it read.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::READ;
use crate::models::ContactMessage;
use cms_kernel::models::User;
use cms_kernel::tools::{Effect, Tool, ToolFuture, args, limit};

pub const TOOLS: &[Tool] = &[Tool {
    name: "contact_messages_list",
    title: "Read the message inbox",
    description: "Lists messages sent with the contact form and the forms module's forms, newest first: who sent each, the form, the message or the form's answers, and whether staff have read it. Set `unread` to see only unread ones.",
    input: r#"{"type":"object","properties":{"unread":{"type":"boolean"},"form":{"type":"string","description":"Only submissions of the form with this name."},"limit":{"type":"integer","minimum":1,"maximum":100},"offset":{"type":"integer","minimum":0}}}"#,
    effect: Effect::Read,
    permission: Some(READ),
    run: list,
}];

#[derive(Deserialize)]
struct Filters {
    #[serde(default)]
    unread: bool,
    form: Option<String>,
    limit: Option<u64>,
    offset: Option<u64>,
}

fn list(_user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let filters: Filters = args(input)?;
        let mut query = ContactMessage::on_site();
        if filters.unread {
            query = query.filter(ContactMessage::read_at.is_null());
        }
        if let Some(form) = filters.form {
            query = query.filter(ContactMessage::form.eq(form));
        }
        Ok(json!(inbox(query, filters.limit, filters.offset).await?))
    })
}

/// Messages from `query`, newest first, as the assistant reads them: a page of `limit` after
/// `offset`, with the total and how many are unread.
pub async fn inbox(
    query: laravel::db::Builder<ContactMessage>,
    limit_to: Option<u64>,
    offset: Option<u64>,
) -> laravel::Result<Value> {
    let total = query.clone().count().await?;
    let unread = query.clone().filter(ContactMessage::read_at.is_null()).count().await?;
    let items: Vec<Value> = query
        .order_by(ContactMessage::id.desc())
        .offset(offset.unwrap_or(0))
        .limit(limit(limit_to))
        .get()
        .await?
        .into_iter()
        .map(|message| {
            json!({
                "id": message.id,
                "name": message.name,
                "email": message.email,
                "form": message.form.as_deref().unwrap_or("Contact form"),
                "message": message.message,
                "fields": message.fields.as_deref().and_then(|fields| serde_json::from_str::<Value>(fields).ok()),
                "locale": message.locale,
                "read": message.read_at.is_some(),
                "sent_at": message.created_at,
            })
        })
        .collect();
    Ok(json!({ "total": total, "unread": unread, "items": items }))
}
