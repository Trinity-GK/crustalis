//! What search engines read besides the pages themselves: `/sitemap.xml`, `/robots.txt` and
//! structured data (JSON-LD) on the home page and live pages. A page's own search title,
//! description, share image and `noindex` are the kernel's. Off with `SEO_ENABLED=false`, removed
//! with `npm run module:remove seo`.

pub mod sitemap;
pub mod structured_data;

use laravel::config::{Config, Section};
use laravel::prelude::*;

use cms_kernel::config::cms::AppRole;
use cms_kernel::modules::{Extensions, Module, Task};
use cms_module_pages::hooks::Crumb;
use cms_module_pages::hooks::PageHooks;
use cms_module_pages::models::LocalizedPage;

pub static MODULE: Seo = Seo;

pub struct Seo;

#[derive(Debug, Clone, Section)]
pub struct SeoConfig {
    /// Whether the site serves a sitemap and robots.txt and describes its pages with structured data.
    #[env("SEO_ENABLED", default = true)]
    pub enabled: bool,
}

impl Module for Seo {
    fn name(&self) -> &'static str {
        "seo"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<SeoConfig>().enabled
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn PageHooks>(self);
    }

    /// The sitemap and robots.txt change only with the pages and settings they're built from.
    fn cacheable_routes(&self) -> Vec<String> {
        vec!["/sitemap.xml".to_owned(), "/robots.txt".to_owned()]
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route.get("/sitemap.xml", sitemap::sitemap);
            route.get("/robots.txt", sitemap::robots);
        }
    }
}

impl PageHooks for Seo {
    fn describe_page<'a>(&'a self, page: Option<&'a LocalizedPage>, trail: &'a [Crumb]) -> Task<'a> {
        Box::pin(async move {
            match page {
                Some(page) => structured_data::article(page, trail).await,
                None => structured_data::site().await,
            }
        })
    }
}
