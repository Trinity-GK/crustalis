//! A form builder: staff with `forms.manage` make forms in the admin (Admin → Forms), editors put
//! them on pages with a ```` ```form ```` block, and submissions land in the core's inbox
//! (Admin → Messages) and the form's notification addresses. See docs/content.md.
//! Off with `FORMS_ENABLED=false`, removed with
//! `npm run module:remove forms`.

pub mod admin;
pub mod models;
pub mod site;
pub mod tools;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::http::precognition::precognitive;
use cms_kernel::models::Permission;
use cms_kernel::modules::{Extensions, Module, escape};
use cms_kernel::support::i18n::{self, Bundle};
use cms_module_pages::hooks::{Block, BlockInput, BlockType, Fields, PageHooks};

pub static MODULE: Forms = Forms;

pub struct Forms;

/// Staff need this for the module's admin pages; grant it in Admin → Roles (admins hold it already).
pub const MANAGE: Permission = Permission::Module("forms.manage");

/// The ```` ```form ```` block: a card linking to the form, so it works without JavaScript.
const BLOCKS: &[Block] = &[Block {
    kind: "form",
    render: render_block,
    classes: &[
        ("div", &["forms-block"]),
        ("p", &["forms-block-text"]),
        ("a", &["forms-button"]),
    ],
}];

/// ````markdown
/// ```form
/// form: quote-request
/// text: Tell us about your project.
/// button: Request a quote
/// ```
/// ````
fn render_block(source: &str) -> String {
    let fields = Fields::parse(source);
    let Some(slug) = fields.get("form").filter(|slug| {
        slug.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    }) else {
        return String::new();
    };
    let text = fields
        .get("text")
        .map(|text| format!(r#"<p class="forms-block-text">{}</p>"#, escape(text)))
        .unwrap_or_default();
    let button = fields
        .get("button")
        .map(str::to_owned)
        .unwrap_or_else(|| i18n::trans("Open the form"));

    format!(
        r#"<div class="not-prose cms-block forms-block">{text}<p class="forms-block-text"><a class="forms-button" href="/forms/{slug}">{}</a></p></div>"#,
        escape(&button)
    )
}

#[derive(Debug, Clone, Section)]
pub struct FormsConfig {
    /// Whether the module's pages are served.
    #[env("FORMS_ENABLED", default = true)]
    pub enabled: bool,
}

impl Module for Forms {
    fn site_scoped(&self) -> &'static [cms_kernel::support::sites::Scoped] {
        use cms_kernel::support::sites::Scoped;
        &[Scoped::Site("form", "forms")]
    }

    fn name(&self) -> &'static str {
        "forms"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<FormsConfig>().enabled
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn PageHooks>(self);
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route.get("/forms/{slug}", site::show);
            route
                .post("/forms/{slug}/submissions", site::store)
                .middleware(Throttle::per_minute(5).bucket("forms"));
        }
        if role.serves_admin() {
            // The same guards as the core's admin pages, plus the module's own permission.
            route
                .prefix("/admin/forms")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(MANAGE),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::index);
                    route.get("/create", admin::create);
                    route.post("/", admin::store).middleware(precognitive);
                    route.get("/{form}/edit", admin::edit);
                    route.put("/{form}", admin::update).middleware(precognitive);
                    route.delete("/{form}", admin::destroy);

                    // `npm run make:resource -- … --module=forms` adds admin routes above this line.
                });
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(MANAGE, "Manage forms")]
    }

    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show the module's entry.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": laravel::config().section::<FormsConfig>().enabled })),
            Bundle::Site => None,
        }
    }
}

impl PageHooks for Forms {
    fn blocks(&self) -> &'static [Block] {
        BLOCKS
    }

    fn block_types(&self) -> Vec<BlockType> {
        vec![
            BlockType::new("form", "Form")
                .icon("i-lucide-clipboard-list")
                .field("form", "Form", BlockInput::Text)
                .help("The form's address name, as in /forms/quote-request.")
                .field("text", "Text", BlockInput::Long)
                .field("button", "Button label", BlockInput::Text),
        ]
    }
}
