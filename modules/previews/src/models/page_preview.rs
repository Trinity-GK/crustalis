use laravel::model::{create, model};
use laravel::time::{Timestamp, ToSpan};
use ts_rs::TS;

use cms_kernel::support::fingerprint;

/// A shareable link to a page's current draft (`/preview/{token}`). The token is random and only
/// its hash is kept; the link stops working when it expires or is revoked (deleted).
#[model]
#[derive(TS)]
#[ts(export)]
pub struct PagePreview {
    pub id: u64,
    pub page_id: u64,
    pub created_by: Option<u64>,
    #[serde(skip)]
    #[ts(skip)]
    pub token_hash: String,
    #[ts(type = "string")]
    pub expires_at: Timestamp,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

/// How long a link may last, in days.
pub const LIFETIMES: [i64; 3] = [1, 7, 30];

impl PagePreview {
    /// Makes a link for `page_id` and returns it with its token, which is never stored or shown again.
    pub async fn issue(page_id: u64, created_by: u64, days: i64) -> laravel::Result<(Self, String)> {
        let token = laravel::str::random(48);
        let now = laravel::now().timestamp();
        let expires_at = now.saturating_add((days * 24).hours()).unwrap_or(now);

        let preview = create!(PagePreview {
            page_id,
            created_by,
            token_hash: fingerprint::sha256(&token),
            expires_at,
        })
        .await?;

        Ok((preview, token))
    }

    /// The link `token` belongs to, while it lasts.
    pub async fn open(token: &str) -> laravel::Result<Option<Self>> {
        if token.len() != 48 || !token.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Ok(None);
        }

        Ok(Self::first_where(Self::token_hash.eq(fingerprint::sha256(token)))
            .await?
            .filter(|preview| preview.expires_at > laravel::now().timestamp()))
    }

    pub async fn of(page_id: u64) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::page_id.eq(page_id) & Self::expires_at.gt(laravel::now().timestamp()))
            .order_by(Self::id.desc())
            .get()
            .await
    }
}
