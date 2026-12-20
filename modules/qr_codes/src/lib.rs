//! QR codes for pages and links (docs/features/qr-codes.md): short addresses (`/q/{code}`) that
//! keep working when a page is renamed, counted as their own campaign in analytics, made and
//! downloaded from the page editor, and a `qr` block for any link. Off with
//! `QR_CODES_ENABLED=false`, removed with `npm run module:remove qr_codes`.

pub mod admin;
mod blocks;
pub mod codes;
mod demo;
pub mod drawing;
mod images;
mod visits;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{Extensions, Module, SectionFuture, SeedHooks, Task};
use cms_kernel::support::i18n::{self, Bundle};
use cms_kernel::support::sites::Scoped;
use cms_module_pages::hooks::{Block, BlockType, PageHooks};
use cms_module_pages::models::{Page, PagePolicy};

pub static MODULE: QrCodes = QrCodes;

pub struct QrCodes;

/// Lists every code on the site, and removes any of them. Making a page's codes only takes being
/// allowed to edit the page.
pub const MANAGE: Permission = Permission::Module("qr_codes.manage");

#[derive(Debug, Clone, Section)]
pub struct QrCodesConfig {
    /// Whether codes, `/q/…` and the `qr` block are served.
    #[env("QR_CODES_ENABLED", default = true)]
    pub enabled: bool,
}

impl Module for QrCodes {
    fn name(&self) -> &'static str {
        "qr_codes"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<QrCodesConfig>().enabled
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn SeedHooks>(self);
        extensions.add::<dyn PageHooks>(self);
    }

    fn site_scoped(&self) -> &'static [Scoped] {
        &[Scoped::Site("qr_code", "qr_codes")]
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route
                .get("/q/{code}", visits::show)
                .middleware(Throttle::per_minute(60).bucket("qr"));
        }
        // On both, so the admin's page preview shows a block's code too.
        route
            .get("/qr.svg", images::show)
            .middleware(Throttle::per_minute(120).bucket("qr-images"));

        if role.serves_admin() {
            route
                .prefix("/admin/qr-codes")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::index).middleware(require_permission(MANAGE));
                    route.post("/", admin::store);
                    route.get("/{code}/image", admin::show);
                    route.delete("/{code}", admin::destroy);
                });
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(MANAGE, "See and remove every QR code")]
    }

    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show the module's entry.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": laravel::config().section::<QrCodesConfig>().enabled })),
            Bundle::Site => None,
        }
    }
}

impl SeedHooks for QrCodes {
    fn demo(&self) -> Task<'_> {
        Box::pin(demo::demo())
    }
}

impl PageHooks for QrCodes {
    fn blocks(&self) -> &'static [Block] {
        blocks::BLOCKS
    }

    fn block_types(&self) -> Vec<BlockType> {
        blocks::block_types()
    }

    fn editor_panel<'a>(&'a self, page: &'a Page, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            if !user.can(PagePolicy::update, page).await? {
                return Ok(None);
            }
            let live = page.status == cms_module_pages::models::PageStatus::Published && page.deleted_at.is_none();

            Ok(Some(json!({
                "codes": admin::of_page(page).await?,
                "live": live,
                "locales": i18n::locales().supported(),
                "contentLocale": i18n::locales().content_default(),
            })))
        })
    }
}
