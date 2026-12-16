//! A writing assistant in the page editor: a search description, a headline, a summary, a shorter
//! or plainer body, or fixed spelling, from Anthropic, OpenAI or a local OpenAI-compatible model.
//! Staff pick the provider and key under Admin → Settings → AI; until one is set up, nothing shows.
//! Suggestions fill the editor's form and are saved only when the editor saves the page, so approvals,
//! locks and revisions apply as always. Other modules ask the same provider, under the same monthly
//! budget, with [`complete`], and hold a conversation in which the model calls tools with
//! [`chat::converse`].
//! Off with `AI_ENABLED=false`, removed with `npm run module:remove ai`.

pub mod chat;
pub mod provider;
pub mod suggestions;
pub mod usage;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{Extensions, Module, SectionFuture, Setting};
use cms_module_pages::hooks::PageHooks;
use cms_module_pages::models::{Page, PagePolicy};

pub use provider::{Answer, Failure, Prompt, complete};

pub static MODULE: Ai = Ai;

pub struct Ai;

/// Staff need this to ask for suggestions; admins hold it already. Each request costs money, so
/// it's granted on purpose, in Admin → Roles.
pub const USE: Permission = Permission::Module("ai.use");

const PROVIDERS: &[(&str, &str)] = &[
    ("anthropic", "Anthropic (Claude)"),
    ("openai", "OpenAI"),
    ("compatible", "Another OpenAI-compatible service, such as Ollama"),
];

/// Staff change these under Admin → Settings → AI.
const SETTINGS: &[Setting] = &[
    Setting::choice("provider", "Provider", PROVIDERS).destination(),
    Setting::secret("api_key", "API key").help("Stored encrypted. A local service such as Ollama needs none."),
    Setting::text("base_url", "Address")
        .destination()
        .help("Only for another service: its address, such as http://localhost:11434. Leave empty for Anthropic and OpenAI."),
    Setting::text("writing_model", "Model for rewriting")
        .help("Empty means Claude Sonnet 5.5 with Anthropic. OpenAI and other services need a model name."),
    Setting::text("quick_model", "Model for short texts")
        .help("Search descriptions, headlines and summaries. Empty means Claude Haiku 5.5 with Anthropic, or the model for rewriting."),
    Setting::number("monthly_tokens", "Tokens a month", 0, 1_000_000_000, "2000000")
        .help("The most the site may use each month, counting what is sent and received. 0 means no limit."),
];

#[derive(Debug, Clone, Section)]
pub struct AiConfig {
    /// Whether the assistant is offered at all.
    #[env("AI_ENABLED", default = true)]
    pub enabled: bool,
    /// Suggestions each person may ask for per minute.
    #[env("AI_PER_MINUTE", default = 10)]
    pub per_minute: u32,
}

impl Module for Ai {
    fn name(&self) -> &'static str {
        "ai"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<AiConfig>().enabled
    }

    /// What the assistant used, for the admin.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &["ai_usage"]
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn PageHooks>(self);
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_admin() {
            route
                .prefix("/admin/ai")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(USE),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.post("/suggestions", suggestions::store);
                });
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(USE, "Use the AI writing assistant")]
    }

    fn settings(&self) -> &'static [Setting] {
        SETTINGS
    }
}

impl PageHooks for Ai {
    /// The assistant's buttons, for staff with `ai.use` who may edit the page, once a provider is
    /// set up. Without one, the editor shows nothing of it.
    fn editor_panel<'a>(&'a self, page: &'a Page, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            if provider::Provider::current().await?.is_none()
                || !user.can_do(USE).await?
                || !user.can(PagePolicy::update, page).await?
            {
                return Ok(None);
            }
            let (used, limit) = usage::this_month().await?;

            Ok(Some(json!({ "used": used, "limit": limit })))
        })
    }
}
