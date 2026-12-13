//! The inbox for the site's contact form, for roles with `messages.read`.

use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;

use crate::models::ContactMessage;

#[laravel::query]
pub struct InboxFilters {
    /// Only this form's submissions (the forms module links here).
    form: Option<String>,
}

/// The inbox as its filters narrow it; the exports module downloads the same.
pub fn filtered(filters: &InboxFilters) -> laravel::db::Builder<ContactMessage> {
    let mut messages = ContactMessage::on_site();
    if let Some(form) = &filters.form {
        messages = messages.filter(ContactMessage::form.eq(form.clone()));
    }
    messages
}

pub async fn index(Query(filters): Query<InboxFilters>) -> laravel::Result<Page> {
    let messages = filtered(&filters)
        .order_by(ContactMessage::id.desc())
        .paginate(25)
        .await?
        .with_query_string();
    let unread = ContactMessage::on_site()
        .filter(ContactMessage::read_at.is_null())
        .count()
        .await?;

    Ok(inertia::render(
        "admin/messages/Index",
        props! { "inbox" => messages, unread, "form" => filters.form },
    ))
}

/// Opening a message marks it read.
pub async fn show(mut message: ContactMessage) -> laravel::Result<Page> {
    if message.read_at.is_none() {
        update!(message {
            read_at: laravel::now()
        })
        .await?;
    }

    Ok(inertia::render("admin/messages/Show", props! { message }))
}

pub async fn destroy(message: ContactMessage) -> laravel::Result<Redirect> {
    message.delete().await?;
    inertia::flash("toast", "Message deleted.")?;

    Ok(redirect!(index))
}
