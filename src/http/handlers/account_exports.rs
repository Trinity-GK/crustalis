//! "Download my data": everything the CMS keeps about the signed-in person, as one JSON file
//! (GDPR article 15 and 20). Secrets (password hash, 2FA secret, token hashes, passkey keys) are
//! left out.

use laravel::db::{self, col};
use laravel::http::Download;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

use crate::models::{AuditLog, ContactMessage, Media, Page, Passkey, PersonalAccessToken, SocialAccount, User};

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Download> {
    let export = json!({
        "exported_at": laravel::now().timestamp(),
        "account": {
            "id": user.id,
            "name": user.name,
            "email": user.email,
            "email_verified_at": user.email_verified_at,
            "role": user.role,
            "locale": user.locale,
            "two_factor_enabled": user.two_factor_confirmed_at.is_some(),
            "suspended_at": user.suspended_at,
            "created_at": user.created_at,
            "updated_at": user.updated_at,
        },
        "sessions": sessions(&user).await?,
        "api_tokens": api_tokens(&user).await?,
        "passkeys": passkeys(&user).await?,
        "linked_accounts": linked_accounts(&user).await?,
        "activity": activity(&user).await?,
        "pages_written": pages(&user).await?,
        "media_uploaded": media(&user).await?,
        "contact_messages": contact_messages(&user).await?,
        "modules": crate::modules::personal_data(&user).await?,
    });

    let name = format!("account-data-{}.json", laravel::now().strftime("%Y%m%d"));

    Ok(Download::new(name, serde_json::to_string_pretty(&export)?))
}

async fn sessions(user: &User) -> laravel::Result<Value> {
    let rows: Vec<(Option<String>, Option<String>, Timestamp)> = db::table("sessions")
        .select(["ip_address", "user_agent", "last_activity"])
        .filter(col("user_id").eq(user.id))
        .get()
        .await?;

    Ok(rows
        .into_iter()
        .map(|(ip, agent, last_activity)| json!({ "ip_address": ip, "user_agent": agent, "last_activity": last_activity }))
        .collect())
}

async fn api_tokens(user: &User) -> laravel::Result<Value> {
    Ok(PersonalAccessToken::query()
        .filter(PersonalAccessToken::user_id.eq(user.id))
        .get()
        .await?
        .into_iter()
        .map(|token| {
            json!({
                "name": token.name,
                "abilities": token.abilities,
                "last_used_at": token.last_used_at,
                "expires_at": token.expires_at,
                "created_at": token.created_at,
            })
        })
        .collect())
}

async fn passkeys(user: &User) -> laravel::Result<Value> {
    Ok(Passkey::query()
        .filter(Passkey::user_id.eq(user.id))
        .get()
        .await?
        .into_iter()
        .map(|passkey| json!({ "name": passkey.name, "last_used_at": passkey.last_used_at, "created_at": passkey.created_at }))
        .collect())
}

async fn linked_accounts(user: &User) -> laravel::Result<Value> {
    Ok(SocialAccount::query()
        .filter(SocialAccount::user_id.eq(user.id))
        .get()
        .await?
        .into_iter()
        .map(|account| json!({ "provider": account.provider.as_str(), "linked_at": account.created_at }))
        .collect())
}

/// What the audit log recorded them doing, and what was done to their account.
async fn activity(user: &User) -> laravel::Result<Value> {
    let about_them = AuditLog::subject_type.eq("user") & AuditLog::subject_id.eq(user.id as i64);

    Ok(AuditLog::query()
        .filter(AuditLog::actor_id.eq(user.id) | about_them)
        .order_by(AuditLog::id.asc())
        .limit(10_000)
        .get()
        .await?
        .into_iter()
        .map(|entry| {
            json!({
                "event": entry.event,
                "description": entry.description,
                "ip_address": entry.ip_address,
                "user_agent": entry.user_agent,
                "at": entry.created_at,
            })
        })
        .collect())
}

async fn pages(user: &User) -> laravel::Result<Value> {
    Ok(Page::on_site()
        .filter(Page::author_id.eq(user.id))
        .get()
        .await?
        .into_iter()
        .map(|page| json!({ "id": page.id, "title": page.title, "path": page.address(), "status": page.status }))
        .collect())
}

async fn media(user: &User) -> laravel::Result<Value> {
    Ok(Media::query()
        .filter(Media::uploaded_by.eq(user.id))
        .get()
        .await?
        .into_iter()
        .map(|media| json!({ "name": media.original_name, "url": media.urls().original, "uploaded_at": media.created_at }))
        .collect())
}

async fn contact_messages(user: &User) -> laravel::Result<Value> {
    Ok(ContactMessage::query()
        .filter(ContactMessage::email.eq(&user.email))
        .get()
        .await?
        .into_iter()
        .map(|message| json!({ "name": message.name, "message": message.message, "sent_at": message.created_at }))
        .collect())
}
