//! PDFs made in the process with Typst (`typesetting`), with no browser to install: printable pages
//! (`pages`), linked under pages of the types chosen in Settings → PDF, and documents for other
//! modules (`templates::render`). Templates are Typst, kept as versions and previewed under Admin →
//! PDF templates. Off with `PDF_ENABLED=false`, removed with `npm run module:remove pdf`.

pub mod admin;
mod demo;
pub mod markdown;
pub mod pages;
pub mod templates;
pub mod typesetting;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::models::Permission;
use cms_kernel::modules::{Extensions, Module, SectionFuture, SeedHooks, Setting, Task};
use cms_kernel::support::i18n::Bundle;
use cms_kernel::support::sites::Scoped;
use cms_module_pages::hooks::PageHooks;
use cms_module_pages::models::Page;

pub use templates::{PdfHooks, Starter, render};

pub static MODULE: Pdf = Pdf;

pub struct Pdf;

/// Staff need this to change the templates; admins hold it already.
pub const MANAGE: Permission = Permission::Module("pdf.manage");

/// The accent colour until staff choose one: the site's own.
pub const ACCENT: &str = "#4f39f6";

const SETTINGS: &[Setting] = &[
    Setting::text("types", "Page types with a PDF link").help(
        "The content types whose pages get a PDF link, by key and separated by commas, such as page or menu. Empty for none.",
    ),
    Setting::choice("paper", "Paper size", &[("a4", "A4"), ("us-letter", "US Letter")]),
    Setting::text("accent", "Accent colour")
        .default(ACCENT)
        .help("Headings and links, as #rrggbb."),
];

#[derive(Debug, Clone, Section)]
pub struct PdfConfig {
    /// Whether PDFs are made: page links, the template admin and other modules' documents.
    #[env("PDF_ENABLED", default = true)]
    pub enabled: bool,
}

impl Module for Pdf {
    fn name(&self) -> &'static str {
        "pdf"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<PdfConfig>().enabled
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn SeedHooks>(self);
        extensions.add::<dyn PageHooks>(self);
        extensions.add::<dyn PdfHooks>(self);
    }

    fn site_scoped(&self) -> &'static [Scoped] {
        &[Scoped::Site("pdf_template", "pdf_templates")]
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            // Typesetting takes a moment; a PDF made once is kept until its page changes.
            route
                .get("/pdf/pages/{page}", pages::show)
                .middleware(Throttle::per_minute(30).bucket("pdf"));
        }
        if role.serves_admin() {
            route
                .prefix("/admin/pdf")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(MANAGE),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::templates::index);
                    route.get("/templates/{template}/edit", admin::templates::edit);
                    route.put("/templates/{template}", admin::templates::update);
                    route.get("/templates/{template}/sample", admin::samples::show);
                    route.post("/templates/{template}/restorations", admin::restorations::store);
                    route
                        .post("/previews", admin::previews::store)
                        .middleware(Throttle::per_minute(60).bucket("pdf-previews"));
                });
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(MANAGE, "Manage PDF templates")]
    }

    fn settings(&self) -> &'static [Setting] {
        SETTINGS
    }

    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": laravel::config().section::<PdfConfig>().enabled })),
            Bundle::Site => None,
        }
    }
}

impl SeedHooks for Pdf {
    fn demo(&self) -> Task<'_> {
        Box::pin(demo::demo())
    }
}

impl PageHooks for Pdf {
    fn page_section<'a>(&'a self, page: &'a Page) -> SectionFuture<'a> {
        Box::pin(pages::section(page))
    }
}

impl PdfHooks for Pdf {
    fn templates(&self) -> &'static [Starter] {
        &[pages::PAGE]
    }
}
