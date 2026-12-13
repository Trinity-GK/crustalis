//! What the site has used this month, against `monthly_tokens` (0 for no limit).

use laravel::db::{self, col, values};
use laravel::prelude::*;

use cms_kernel::modules::settings;
use cms_kernel::support::sites;

fn month() -> String {
    laravel::now().format("%Y-%m").to_string()
}

/// Tokens used this month, and the month's limit (0 for none).
pub async fn this_month() -> laravel::Result<(i64, i64)> {
    let used: Option<i64> = db::table("ai_usage")
        .filter(col("site_id").eq(sites::current_id()) & col("month").eq(month()))
        .value("tokens")
        .await?;
    let limit = settings::of("ai".to_owned()).await?.number("monthly_tokens");

    Ok((used.unwrap_or_default(), limit))
}

/// Whether the month's limit is reached.
pub async fn spent() -> laravel::Result<bool> {
    let (used, limit) = this_month().await?;
    Ok(limit > 0 && used >= limit)
}

pub async fn record(tokens: i64) -> laravel::Result<()> {
    db::table("ai_usage")
        .upsert(
            values! { site_id: sites::current_id(), month: month(), requests: 1i64, tokens: tokens },
            ["site_id", "month"],
            values! {
                requests: col("ai_usage.requests") + db::excluded("requests"),
                tokens: col("ai_usage.tokens") + db::excluded("tokens"),
            },
        )
        .await?;

    Ok(())
}
