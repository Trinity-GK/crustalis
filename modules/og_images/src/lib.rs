//! Link-preview images (`og:image`): `/og/site.png` and `/og/pages/{page}/card.png`, drawn from an
//! SVG template with resvg (`cards`). A page's own share image wins; this is the fallback
//! (`PageHooks::share_image`). Removed with `npm run module:remove og_images`, pages without their own
//! image have none, and the server no longer links resvg.

pub mod cards;
pub mod images;

use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use cms_kernel::config::cms::AppRole;
use cms_kernel::models::LocalizedPage;
use cms_kernel::modules::{Extensions, Module};
use cms_kernel::pages::PageHooks;

pub static MODULE: OgImages = OgImages;

pub struct OgImages;

impl Module for OgImages {
    fn name(&self) -> &'static str {
        "og_images"
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn PageHooks>(self);
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if !role.serves_site() {
            return;
        }
        route
            .middleware(Throttle::per_minute(60).bucket("og-images"))
            .group(|route| {
                route.get("/og/site.png", images::site);
                route.get("/og/pages/{page}/card.png", images::page);
            });
    }
}

impl PageHooks for OgImages {
    /// The page's card, by its last change (`v`), so a day's caching never shows an old title for
    /// long.
    fn share_image(&self, page: Option<&LocalizedPage>) -> Option<String> {
        Some(match page {
            Some(page) => format!(
                "/og/pages/{}/card.png?locale={}&v={}",
                page.page.id,
                page.locale,
                page.page.updated_at.as_second()
            ),
            None => "/og/site.png".to_owned(),
        })
    }
}
