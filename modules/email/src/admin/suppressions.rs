//! The suppression list: addresses the site doesn't email, kept by hash. Staff find one by typing
//! the address (hashed before the lookup), add one by hand, or take one off.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::Suppression;
use crate::sending::address_hash;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;

#[laravel::query]
pub struct SuppressionFilters {
    /// An address, or the hash of one.
    #[default]
    search: String,
    #[default]
    reason: String,
}

pub const REASONS: [&str; 4] = ["unsubscribed", "bounced", "complained", "manual"];

pub async fn index(Query(filters): Query<SuppressionFilters>) -> laravel::Result<Page> {
    let mut query = Suppression::on_site();
    let search = filters.search.trim();
    if !search.is_empty() {
        let hash = match search.len() == 64 && search.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            true => search.to_ascii_lowercase(),
            false => address_hash(search),
        };
        query = query.filter(Suppression::address_hash.eq(hash));
    }
    if REASONS.contains(&filters.reason.as_str()) {
        query = query.filter(Suppression::reason.eq(filters.reason.as_str()));
    }
    let suppressions = query
        .order_by(Suppression::id.desc())
        .paginate(50)
        .await?
        .with_query_string();

    Ok(inertia::render(
        "admin/email/Suppressions",
        props! {
            suppressions,
            "filters" => json!({ "search": filters.search, "reason": filters.reason }),
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct SuppressionInput {
    #[validate(required, email, max_length(255))]
    address: String,
    #[validate(required, one_of("all", "marketing"))]
    scope: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<SuppressionInput>,
) -> laravel::Result<Redirect> {
    let hash = address_hash(&input.address);
    if Suppression::add(&hash, &input.scope, "manual", "admin").await? {
        // The log names the hash, not the address: the list is kept so the address needn't be.
        record(
            &user,
            "email.suppression_added",
            format!("Added {} to the email suppression list", short(&hash)),
        )
        .await;
    }
    inertia::flash("toast", "Address added to the suppression list.")?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>, suppression: Suppression) -> laravel::Result<Redirect> {
    record(
        &user,
        "email.suppression_removed",
        format!(
            "Removed {} from the email suppression list",
            short(&suppression.address_hash)
        ),
    )
    .await;
    suppression.delete().await?;
    inertia::flash("toast", "Address removed from the suppression list.")?;

    Ok(Redirect::back())
}

fn short(hash: &str) -> String {
    format!("{}…", &hash[..hash.len().min(12)])
}

async fn record(user: &User, event: &'static str, description: String) {
    Entry::new(event, description).by(user.id).record().await;
}
