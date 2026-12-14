//! Admin → Settings → Email → Backup providers: tried in order when the main provider can't send
//! (see `support::mail_providers`). Each has the same settings as the main one.

use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::mail_settings::{MAX_BACKUPS, MailSettingInput, providers, save};
use cms_kernel::http::precognition::Form;
use cms_kernel::models::{MailSetting, User};
use cms_kernel::support::audit::Entry;
use cms_kernel::support::mail_providers;

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Form(input): Form<MailSettingInput>,
) -> laravel::Result<Redirect> {
    let saved = providers().await?;
    let Some(last) = saved.last() else {
        invalid!(provider => "Save the main provider first.");
    };
    if saved.len() > MAX_BACKUPS {
        invalid!(provider => "There are three backups already. Remove one first.");
    }
    let position = last.position + 1;
    save(input, None, position).await?;

    Entry::new("mail_settings.backup_added", "Added a backup email provider")
        .by(user.id)
        .record()
        .await;
    inertia::flash("toast", "Backup provider added. Send it a test email to check it.")?;

    Ok(Redirect::back())
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mail_setting: MailSetting,
    Form(input): Form<MailSettingInput>,
) -> laravel::Result<Redirect> {
    let position = mail_setting.position;
    save(input, Some(mail_setting), position).await?;

    Entry::new("mail_settings.backup_updated", "Changed a backup email provider")
        .by(user.id)
        .record()
        .await;
    inertia::flash("toast", "Backup provider saved.")?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>, mail_setting: MailSetting) -> laravel::Result<Redirect> {
    mail_setting.delete().await?;
    mail_providers::forget().await?;

    Entry::new("mail_settings.backup_removed", "Removed a backup email provider")
        .by(user.id)
        .record()
        .await;
    inertia::flash("toast", "Backup provider removed.")?;

    Ok(Redirect::back())
}
