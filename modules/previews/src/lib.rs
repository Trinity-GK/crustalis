//! Shareable preview links (docs/content.md#preview-links): staff who may edit a page or entry make
//! links to its current draft, lasting 1, 7 or 30 days, from a panel in its editor, and anyone
//! holding one sees the draft at `/preview/{token}` until it expires or is revoked.
//! Off with `PREVIEWS_ENABLED=false`, removed with `npm run module:remove previews`.

pub mod admin;
pub mod models;
pub mod page_previews;
pub mod tools;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{AccountHooks, Extensions, Module, SectionFuture, Task};
use cms_module_pages::hooks::PageHooks;
use cms_module_pages::models::{Page, PagePolicy};

pub static MODULE: Previews = Previews;

pub struct Previews;

#[derive(Debug, Clone, Section)]
pub struct PreviewsConfig {
    /// Whether preview links can be made and opened.
    #[env("PREVIEWS_ENABLED", default = true)]
    pub enabled: bool,
}

impl Module for Previews {
    fn name(&self) -> &'static str {
        "previews"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<PreviewsConfig>().enabled
    }

    /// Preview links of drafts, for staff.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &["page_previews"]
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn AccountHooks>(self);
        extensions.add::<dyn PageHooks>(self);
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route
                .get("/preview/{token}", page_previews::show)
                .middleware(Throttle::per_minute(60).bucket("preview"));
        }
        if role.serves_admin() {
            // The core's admin guards; the handlers check the page's own policy.
            route
                .prefix("/admin/pages/{page}/previews")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.post("/", admin::page_previews::store);
                    route.delete("/{preview}", admin::page_previews::destroy);
                });
        }
    }
}

impl AccountHooks for Previews {
    /// The page's links still in force, for staff who may edit it.
    /// Links someone made stop working when their account goes, so a draft isn't shown on the
    /// word of a person who's gone.
    fn forget<'a>(&'a self, user: &'a User) -> Task<'a> {
        Box::pin(async move {
            models::PagePreview::query()
                .filter(models::PagePreview::created_by.eq(user.id))
                .delete()
                .await?;
            Ok(())
        })
    }
}

impl PageHooks for Previews {
    fn editor_panel<'a>(&'a self, page: &'a Page, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            if !user.can(PagePolicy::update, page).await? {
                return Ok(None);
            }
            Ok(Some(
                json!({ "previews": admin::page_previews::listed(page.id).await? }),
            ))
        })
    }
}
