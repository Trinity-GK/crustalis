//! Calls a plugin asked to have later (capability `defer`): kept in `plugin_deferred`, so they
//! survive restarts, and run by `plugins:deferred` every minute as `on-event` calls named
//! `later.<name>`. They're dropped when the plugin is switched off on the site or removed, and with
//! the account of a person whose token their data holds.

use laravel::model::create;
use laravel::prelude::*;

use cms_kernel::models::User;
use cms_kernel::support::sites;

use crate::models::{Deferred, PersonToken};
use crate::registry;
use crate::runtime::Caller;

/// The furthest ahead a call may be put.
pub const MOST_SECONDS: u32 = 30 * 24 * 60 * 60;
/// The most calls waiting per plugin and site.
pub const MOST_WAITING: u64 = 10_000;

pub async fn defer(caller: &Caller, site: u64, seconds: u32, name: &str, data: &str) -> Result<(), String> {
    if seconds > MOST_SECONDS {
        return Err("A call can be put off for at most 30 days.".into());
    }
    let valid_name = !name.is_empty()
        && name.len() <= 60
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'));
    if !valid_name {
        return Err("The name needs 1 to 60 letters, digits, _, - or .".into());
    }
    if data.len() > 64 * 1024 {
        return Err("The data is larger than 64 KB.".into());
    }
    let waiting = Deferred::query()
        .filter(Deferred::plugin_id.eq(caller.plugin_id))
        .filter(Deferred::site_id.eq(site))
        .count()
        .await
        .map_err(|error| error.to_string())?;
    if waiting >= MOST_WAITING {
        return Err("The plugin already has 10,000 calls waiting on this site.".into());
    }
    create!(Deferred {
        plugin_id: caller.plugin_id,
        site_id: site,
        name: name,
        data: data,
        due_at: (laravel::now() + i64::from(seconds).seconds()).timestamp(),
    })
    .await
    .map_err(|error| error.to_string())?;
    Ok(())
}

/// Runs the calls that are due, oldest first, each once; how many ran.
pub async fn run_due() -> laravel::Result<usize> {
    registry::load().await?;
    let due = Deferred::query()
        .filter(Deferred::due_at.le(laravel::now().timestamp()))
        .order_by(Deferred::due_at.asc())
        .limit(500)
        .get()
        .await?;
    let mut ran = 0;
    for call in due {
        // Taken before it runs, so a plugin that fails isn't called again and again.
        let id = call.id;
        if Deferred::query().filter(Deferred::id.eq(id)).delete().await? == 0 {
            continue;
        }
        let Some(active) = registry::on(call.site_id)
            .into_iter()
            .find(|active| active.plugin.id == call.plugin_id)
        else {
            continue;
        };
        let Some(code) = &active.plugin.code else {
            continue;
        };
        sites::enter(call.site_id);
        code.on_event(&active.caller, &format!("later.{}", call.name), &call.data)
            .await;
        sites::leave();
        ran += 1;
    }
    Ok(ran)
}

/// Drops `plugin`'s calls on `site`, or on every site.
pub async fn drop_for(plugin: u64, site: Option<u64>) -> laravel::Result<()> {
    let mut query = Deferred::query().filter(Deferred::plugin_id.eq(plugin));
    if let Some(site) = site {
        query = query.filter(Deferred::site_id.eq(site));
    }
    query.delete().await?;
    Ok(())
}

/// The calls whose data names `user` by a token a plugin got.
pub async fn about(user: &User) -> laravel::Result<Vec<Deferred>> {
    let tokens = PersonToken::query()
        .filter(
            PersonToken::user_id.eq(user.id) | PersonToken::address_hash.eq(crate::people::address_hash(&user.email)),
        )
        .get()
        .await?;
    let mut calls = Vec::new();
    for token in tokens {
        calls.extend(
            Deferred::query()
                .filter(Deferred::plugin_id.eq(token.plugin_id))
                .filter(Deferred::site_id.eq(token.site_id))
                .filter(Deferred::data.like(format!("%{}%", token.token)))
                .get()
                .await?,
        );
    }
    Ok(calls)
}
