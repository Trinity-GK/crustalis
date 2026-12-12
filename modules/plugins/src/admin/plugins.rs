//! The installed plugins: upload (`plugins.install`), review and remove.

use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use cms_kernel::models::User;

use super::{Installed, PluginSummary, all, install, loaded, remove, summary};
use crate::models::Plugin;
use crate::{INSTALL, PluginsConfig, package};

#[laravel::input]
#[validate(authenticated)]
pub struct NewPackage {
    #[validate(required, max_kilobytes(5120))]
    file: UploadedFile,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let plugins: Vec<PluginSummary> = all().await?.iter().map(|(row, plugin)| summary(row, plugin)).collect();
    let config = laravel::config();
    let config = config.section::<PluginsConfig>();

    Ok(inertia::render(
        "admin/plugins/Index",
        props! {
            "installed" => plugins,
            "canInstall" => user.can_do_everywhere(INSTALL).await?,
            "allowUnsigned" => config.allow_unsigned,
            "trustsKeys" => !config.trusted().is_empty(),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewPackage>,
) -> laravel::Result<Redirect> {
    let config = laravel::config();
    let config = config.section::<PluginsConfig>();
    let bytes = input.file.bytes().await?;
    let package = match package::read(&bytes, &config.trusted(), config.allow_unsigned) {
        Ok(package) => package,
        Err(message) => invalid!(file => message),
    };

    let (row, toast) = match install(&user, package).await? {
        Installed::New(row) => (row, "Plugin installed. Review it, then switch it on."),
        Installed::Updated(row) => (row, "Plugin updated."),
        Installed::UpdatedAndOff(row) => (
            row,
            "Plugin updated. It asks for more than before, so it's off on every site until you switch it on again.",
        ),
    };
    inertia::flash("toast", toast)?;

    Ok(Redirect::to(format!("/admin/plugins/{}", row.id)))
}

pub async fn show(Authenticated(user): Authenticated<User>, plugin: Plugin) -> laravel::Result<Page> {
    let loaded = loaded(&plugin).await?;

    Ok(inertia::render(
        "admin/plugins/Show",
        props! {
            "plugin" => summary(&plugin, &loaded),
            "mail" => super::plugin_mail_limits::summary(&plugin, &loaded.manifest).await?,
            "settingFields" => loaded.settings.iter().map(|setting| setting.field()).collect::<Vec<_>>(),
            "pageFields" => loaded.page_fields.iter().map(|field| field.field()).collect::<Vec<_>>(),
            "canInstall" => user.can_do_everywhere(INSTALL).await?,
        },
    ))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, plugin: Plugin) -> laravel::Result<Redirect> {
    remove(&user, plugin).await?;
    inertia::flash("toast", "Plugin removed.")?;

    Ok(Redirect::to("/admin/plugins"))
}
