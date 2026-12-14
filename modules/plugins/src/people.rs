//! Person tokens: what a plugin gets in place of who an event is about. A token is opaque, tied to
//! one plugin and site, and lasts 30 days, so a plugin can name the person back to the host (to
//! answer someone who wrote in) without ever learning their address or account.

use laravel::model::create;
use laravel::prelude::*;
use sha2::{Digest, Sha256};

use cms_kernel::events::Person;
use cms_kernel::models::User;

use crate::models::PersonToken;
use crate::package::hex;

/// How long a token names its person.
pub const LIFETIME_DAYS: i64 = 30;

/// A new token for `person`, for `plugin` on `site`.
pub async fn token_for(plugin: u64, site: u64, person: &Person) -> laravel::Result<String> {
    // 152 random bits: with `p_`, 40 characters, the column's length (which only PostgreSQL holds to).
    let mut bytes = [0u8; 19];
    getrandom::fill(&mut bytes).map_err(|error| laravel::Error::msg(error.to_string()))?;
    let token = format!("p_{}", hex(&bytes));
    let (user_id, address) = match person {
        Person::User(id) => (Some(*id), None),
        Person::Address(address) => (None, Some(address.trim().to_lowercase())),
    };
    create!(PersonToken {
        token: token.as_str(),
        plugin_id: plugin,
        site_id: site,
        user_id,
        address_hash: address.as_deref().map(address_hash).unwrap_or_default(),
        address,
        expires_at: (laravel::now() + LIFETIME_DAYS.days()).timestamp(),
    })
    .await?;
    Ok(token)
}

/// Who `token` names, if `plugin` got it on `site` and it hasn't expired.
pub async fn person(plugin: u64, site: u64, token: &str) -> laravel::Result<Option<Person>> {
    let Some(row) = PersonToken::query()
        .filter(PersonToken::token.eq(token))
        .filter(PersonToken::plugin_id.eq(plugin))
        .filter(PersonToken::site_id.eq(site))
        .filter(PersonToken::expires_at.gt(laravel::now().timestamp()))
        .first()
        .await?
    else {
        return Ok(None);
    };
    Ok(match (row.user_id, row.address) {
        (Some(id), _) => Some(Person::User(id)),
        (None, Some(address)) => Some(Person::Address(address.into_inner())),
        (None, None) => None,
    })
}

/// Drops the tokens naming `user`, by account or by their address, when they're deleted.
pub async fn forget(user: &User) -> laravel::Result<()> {
    PersonToken::query()
        .filter(PersonToken::user_id.eq(user.id) | PersonToken::address_hash.eq(address_hash(&user.email)))
        .delete()
        .await?;
    Ok(())
}

/// Drops the tokens that no longer name anyone.
pub async fn prune() -> laravel::Result<u64> {
    PersonToken::query()
        .filter(PersonToken::expires_at.le(laravel::now().timestamp()))
        .delete()
        .await
}

pub(crate) fn address_hash(address: &str) -> String {
    hex(&Sha256::digest(address.trim().to_lowercase().as_bytes()))
}
