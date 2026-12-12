//! How many emails a plugin may send on the current site (`plugins.manage`), shown with what it
//! sent and had refused in the last day.

use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde::Serialize;
use ts_rs::TS;

use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::sites;

use crate::mail::{Limits, PER_RECIPIENT_DAY};
use crate::models::{Plugin, PluginMail, PluginSite};
use crate::package::Manifest;

/// What a plugin's page shows about its email, for a plugin with the `mail` capability.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "PluginMailSummary")]
pub struct MailSummary {
    /// The kinds of recipient it declared.
    pub to: Vec<String>,
    pub per_hour: u32,
    pub per_day: u32,
    pub per_recipient: u32,
    pub sent_today: u32,
    pub refused_today: u32,
}

pub async fn summary(row: &Plugin, manifest: &Manifest) -> laravel::Result<Option<MailSummary>> {
    let Some(code) = &manifest.code else {
        return Ok(None);
    };
    let Some(mail) = code
        .mail
        .as_ref()
        .filter(|_| code.capabilities.iter().any(|own| own == "mail"))
    else {
        return Ok(None);
    };
    let site = sites::current_id();
    let limits = Limits::of(row.id, site, anyone(manifest)).await?;
    let today = PluginMail::query()
        .filter(PluginMail::plugin_id.eq(row.id))
        .filter(PluginMail::site_id.eq(site))
        .filter(PluginMail::created_at.ge((laravel::now() - 24.hours()).timestamp()))
        .get()
        .await?;
    let total = |status: &str, each: fn(&PluginMail) -> i64| {
        let sum: i64 = today.iter().filter(|row| row.status == status).map(each).sum();
        u32::try_from(sum).unwrap_or(u32::MAX)
    };
    Ok(Some(MailSummary {
        to: mail.to.clone(),
        per_hour: limits.per_hour,
        per_day: limits.per_day,
        per_recipient: PER_RECIPIENT_DAY as u32,
        sent_today: total("sent", |row| i64::from(row.count)),
        refused_today: total("refused", |_| 1),
    }))
}

fn anyone(manifest: &Manifest) -> bool {
    manifest
        .code
        .as_ref()
        .is_some_and(|code| code.capabilities.iter().any(|own| own == "mail-anyone"))
}

#[laravel::input]
#[validate(authenticated)]
pub struct LimitsInput {
    #[validate(between(1, 100_000))]
    per_hour: i32,
    #[validate(between(1, 1_000_000))]
    per_day: i32,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    plugin: Plugin,
    Valid(input): Valid<LimitsInput>,
) -> laravel::Result<Redirect> {
    let site = sites::current_id();
    let existing = PluginSite::query()
        .filter(PluginSite::plugin_id.eq(plugin.id))
        .filter(PluginSite::site_id.eq(site))
        .first()
        .await?;
    match existing {
        Some(mut existing) => {
            update!(existing {
                mail_per_hour: Some(input.per_hour),
                mail_per_day: Some(input.per_day),
            })
            .await?
        }
        None => {
            create!(PluginSite {
                plugin_id: plugin.id,
                site_id: site,
                enabled: false,
                settings: None::<String>,
                mail_per_hour: Some(input.per_hour),
                mail_per_day: Some(input.per_day),
            })
            .await?;
        }
    }
    Entry::new(
        "plugin.mail_limits",
        format!(
            "Let the plugin {} send {} emails an hour and {} a day",
            plugin.name, input.per_hour, input.per_day
        ),
    )
    .by(user.id)
    .on("plugin", plugin.id)
    .record()
    .await;
    inertia::flash("toast", "Email limits saved.")?;
    Ok(Redirect::back())
}
