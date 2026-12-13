//! The site's main and footer menus: links to pages or addresses, with a label per language and
//! one level of submenus, edited under Admin → Menus and drawn by the site layout from the shared
//! prop `modules.menus`. Off with `MENUS_ENABLED=false` (the layout then shows a Home link), removed
//! with `npm run module:remove menus`. The `menu_items` table is the kernel's, so it stays either way.

pub mod admin;
pub mod content_icons;
pub mod models;
pub mod site;
pub mod tools;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::prelude::*;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::http::precognition::precognitive;
use cms_kernel::models::Permission;
use cms_kernel::modules::{Module, SectionFuture};
use cms_kernel::support::i18n::Bundle;

pub static MODULE: Menus = Menus;

pub struct Menus;

/// Edit the site's menus. The key is the one roles held when menus were part of the kernel.
pub const MANAGE: Permission = Permission::Module("menus.manage");

#[derive(Debug, Clone, Section)]
pub struct MenusConfig {
    /// Whether the site draws the menus and staff can edit them.
    #[env("MENUS_ENABLED", default = true)]
    pub enabled: bool,
}

impl Module for Menus {
    fn name(&self) -> &'static str {
        "menus"
    }

    fn site_scoped(&self) -> &'static [cms_kernel::support::sites::Scoped] {
        &[cms_kernel::support::sites::Scoped::Site("menu_item", "menu_items")]
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<MenusConfig>().enabled
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_admin() {
            route
                .prefix("/admin/menus")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(MANAGE),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::menu_items::index);
                    route.post("/", admin::menu_items::store).middleware(precognitive);
                    route
                        .put("/{menu_item}", admin::menu_items::update)
                        .middleware(precognitive);
                    route.delete("/{menu_item}", admin::menu_items::destroy);
                    route.put("/{menu_item}/position", admin::menu_item_positions::update);
                });
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(MANAGE, "Edit the site's menus")]
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    /// The main and footer menus in the visitor's language, for the site layout.
    fn shared_props<'a>(&'a self, bundle: Bundle, locale: &'a str) -> SectionFuture<'a> {
        Box::pin(async move {
            match bundle {
                Bundle::Site => Ok(Some(serde_json::to_value(site::for_site(locale).await?)?)),
                // Tells the sidebar (resources/js/admin/nav.ts) the module is on.
                Bundle::Admin => Ok(Some(serde_json::json!({ "enabled": true }))),
            }
        })
    }
}
