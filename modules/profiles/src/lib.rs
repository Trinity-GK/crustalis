//! Public member pages, opt-in (docs/features/profiles.md): a member turns theirs on under Settings →
//! Public profile (`settings`, `avatars`), visitors see it at `/people/{handle}` with what other
//! modules add through the kernel's `Module::profile_section` (`site`), and staff hide one under
//! Admin → Profiles (`admin`) or from a report (`reports`). Off with `PROFILES_ENABLED=false`.

pub mod admin;
pub mod avatars;
pub mod models;
mod reports;
pub mod settings;
pub mod site;
mod tools;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::http::middleware::{LimitBody, Throttle};
use laravel::model::create;
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{
    forbid_while_impersonating, require_permission, require_staff_two_factor, require_verified_email,
};
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{
    AccountHooks, Extensions, Module, PublicPage, PublicPagesFuture, Reportable, SectionFuture, SeedHooks, Task,
};
use cms_kernel::notices::Kind;
use cms_kernel::support::content_cache;
use cms_kernel::support::i18n::Bundle;

use crate::models::Profile;

pub static MODULE: Profiles = Profiles;

pub struct Profiles;

/// Staff need this for Admin → Profiles; grant it in Admin → Roles (admins hold it already).
pub const MANAGE: Permission = Permission::Module("profiles.manage");

/// Tells a member staff hid or showed their profile. Settings → Public profile says so as well.
pub const VISIBILITY_NOTICE: &str = "profiles.visibility";

const NOTICES: &[Kind] = &[Kind::new(
    VISIBILITY_NOTICE,
    "Staff hiding or showing my public profile",
)];

#[derive(Debug, Clone, Section)]
pub struct ProfilesConfig {
    /// Whether members may have public profiles, and staff see Admin → Profiles.
    #[env("PROFILES_ENABLED", default = true)]
    pub enabled: bool,
}

impl Module for Profiles {
    fn name(&self) -> &'static str {
        "profiles"
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn AccountHooks>(self);
        extensions.add::<dyn SeedHooks>(self);
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<ProfilesConfig>().enabled
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route.get("/people/{handle}", site::show);
            // Like the kernel's account pages, not while staff view the site as this member.
            route
                .middleware((Authenticate, forbid_while_impersonating, require_verified_email))
                .group(|route| {
                    route.get("/settings/public-profile", settings::edit);
                    route
                        .put("/settings/public-profile", settings::update)
                        .middleware(Throttle::per_minute(10).bucket("profiles"));
                    route
                        .post("/settings/public-profile/avatar", avatars::store)
                        .middleware((
                            Throttle::per_minute(6).bucket("avatars"),
                            LimitBody::bytes(6 * 1024 * 1024),
                        ));
                    route
                        .delete("/settings/public-profile/avatar", avatars::destroy)
                        .middleware(Throttle::per_minute(6).bucket("avatars"));
                });
        }
        if role.serves_admin() {
            route
                .prefix("/admin/profiles")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(MANAGE),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::index);
                    route.put("/{profile}", admin::update);
                });
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(MANAGE, "Hide member profiles")]
    }

    fn notices(&self) -> &'static [Kind] {
        NOTICES
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    /// Members may report profiles; the reports module takes the reports, when it runs.
    fn reportable(&self) -> Option<&'static dyn Reportable> {
        Some(&reports::Profiles)
    }

    /// Profiles their members let search engines find (PROFILE-5).
    fn public_pages(&self) -> PublicPagesFuture<'_> {
        Box::pin(async {
            let profiles = Profile::on_site()
                .filter(Profile::public.eq(true))
                .filter(Profile::searchable.eq(true))
                .filter(Profile::hidden_at.is_null())
                .order_by(Profile::id)
                .get()
                .await?;
            let members = User::find_many(profiles.iter().map(|profile| profile.user_id).collect::<Vec<_>>()).await?;
            Ok(profiles
                .into_iter()
                .filter(|profile| {
                    members
                        .iter()
                        .any(|member| member.id == profile.user_id && !member.is_suspended())
                })
                .map(|profile| {
                    PublicPage::new(profile.url(), profile.display_name.clone(), "Profiles")
                        .key(format!("profile:{}", profile.id))
                        .updated_at(profile.updated_at)
                })
                .collect())
        })
    }

    /// Settings lists Public profile, and the admin's sidebar Admin → Profiles, while this runs.
    fn props(&self, _bundle: Bundle) -> Option<serde_json::Value> {
        Some(json!({ "enabled": laravel::config().section::<ProfilesConfig>().enabled }))
    }
}

impl AccountHooks for Profiles {
    /// Their profile on each site, without what staff decided about it.
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let profiles = Profile::query().filter(Profile::user_id.eq(user.id)).get().await?;
            if profiles.is_empty() {
                return Ok(None);
            }
            Ok(Some(json!(
                profiles
                    .iter()
                    .map(|profile| json!({
                        "site_id": profile.site_id,
                        "handle": profile.handle,
                        "display_name": profile.display_name,
                        "bio": profile.bio,
                        "links": profile.link_list(),
                        "avatar": profile.avatar_url(),
                        "public": profile.public,
                        "searchable": profile.searchable,
                        "hidden_by_staff_at": profile.hidden_at,
                        "created_at": profile.created_at,
                    }))
                    .collect::<Vec<_>>()
            )))
        })
    }

    /// Deletes their profiles and avatars (PROFILE-8).
    fn forget<'a>(&'a self, user: &'a User) -> Task<'a> {
        Box::pin(async move {
            // Every site's: one query, as the model's own delete refuses another site's row.
            let profiles = Profile::query().filter(Profile::user_id.eq(user.id)).get().await?;
            Profile::query().filter(Profile::user_id.eq(user.id)).delete().await?;
            for profile in &profiles {
                avatars::remove_file((profile.avatar_disk.clone(), profile.avatar_path.clone())).await;
            }
            if profiles.iter().any(|profile| profile.searchable) {
                content_cache::changed().await?;
            }
            Ok(())
        })
    }
}

impl SeedHooks for Profiles {
    /// Public profiles for a few of the showcase's members, one of them findable by search engines.
    fn showcase(&self) -> Task<'_> {
        Box::pin(async move {
            let members = User::query()
                .filter(User::role.eq("user"))
                .order_by(User::id)
                .limit(10)
                .get()
                .await?;
            let bios = [
                (
                    "Gardener and weekend baker. I write about what grows on a small balcony.",
                    true,
                ),
                ("Front-end developer. Ask me about forms.", false),
                ("", false),
            ];
            for (member, (bio, searchable)) in members.iter().filter(|member| !member.is_suspended()).zip(bios) {
                let handle = models::as_handle(&member.name).chars().take(30).collect::<String>();
                if models::handle_problem(&handle).is_some() {
                    continue;
                }
                create!(Profile {
                    user_id: member.id,
                    handle: handle,
                    display_name: member.name.clone(),
                    bio: bio,
                    links: r#"[{"label":"Website","url":"https://example.com"}]"#,
                    public: true,
                    searchable: searchable,
                })
                .await?;
            }
            Ok(())
        })
    }
}
