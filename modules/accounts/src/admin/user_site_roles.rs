//! Someone's role on each site, where it differs from their role everywhere else
//! (docs/multi-site.md). Only admins set these: they're the ones who work across sites.

use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::{Map, Value, json};
use ts_rs::TS;

use cms_kernel::models::{Role, Site, SiteRole, User};
use cms_kernel::support::audit::Entry;

/// One site in the user editor's "Roles on each site": `role` is `null` where their role everywhere
/// else applies.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct SiteRoleChoice {
    pub site_id: u64,
    pub site_name: String,
    pub role: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct SiteRoles {
    /// By site id: a role key, or `null` to follow their role everywhere else.
    #[serde(default)]
    roles: Map<String, Value>,
}

/// The sites to show in the editor, or none while there's only one site or `admin` isn't an admin.
pub async fn choices(admin: &User, user: &User) -> laravel::Result<Vec<SiteRoleChoice>> {
    let sites = Site::query().order_by(Site::id.asc()).get().await?;
    if sites.len() < 2 || !admin.is_admin() || user.is_admin() {
        return Ok(Vec::new());
    }

    let own = SiteRole::query().filter(SiteRole::user_id.eq(user.id)).get().await?;

    Ok(sites
        .into_iter()
        .map(|site| SiteRoleChoice {
            site_id: site.id,
            role: own
                .iter()
                .find(|row| row.site_id == site.id)
                .map(|row| row.role.clone()),
            site_name: site.name,
        })
        .collect())
}

pub async fn update(
    Authenticated(admin): Authenticated<User>,
    user: User,
    Valid(input): Valid<SiteRoles>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(admin.is_admin(), 403)?;
    if user.is_admin() {
        invalid!(roles => "Admins are admins on every site.");
    }

    let roles = Role::all().await?;
    for (site_id, role) in &input.roles {
        let Some(site) = site_id.parse::<u64>().ok() else {
            continue;
        };
        let Some(site) = Site::find(site).await? else {
            continue;
        };
        let role = match role {
            Value::String(key) if roles.iter().any(|role| &role.key == key) => Some(key.clone()),
            Value::Null => None,
            _ => invalid!(roles => "Choose one of the roles."),
        };
        if role.as_deref() == Some(cms_kernel::models::role::SUPER_ROLE) {
            invalid!(roles => "Make someone an admin with their role everywhere.");
        }

        set(&admin, &user, &site, role).await?;
    }

    inertia::flash("toast", "Roles saved.")?;

    Ok(Redirect::back())
}

async fn set(admin: &User, user: &User, site: &Site, role: Option<String>) -> laravel::Result<()> {
    let current = SiteRole::query()
        .filter(SiteRole::site_id.eq(site.id) & SiteRole::user_id.eq(user.id))
        .first()
        .await?;
    if current.as_ref().map(|row| &row.role) == role.as_ref() {
        return Ok(());
    }

    match (current, &role) {
        (Some(row), None) => row.delete().await?,
        (Some(mut row), Some(role)) => update!(row { role: role.clone() }).await?,
        (None, Some(role)) => {
            create!(SiteRole {
                site_id: site.id,
                user_id: user.id,
                role: role.clone(),
            })
            .await?;
        }
        (None, None) => {}
    }

    Entry::new(
        "user.site_role_changed",
        format!(
            "Changed {}'s role on {} to {}",
            user.email,
            site.name,
            role.as_deref().unwrap_or("their role everywhere")
        ),
    )
    .by(admin.id)
    .on("user", user.id)
    .with(json!({ "site_id": site.id, "to": role }))
    .record()
    .await;

    Ok(())
}
