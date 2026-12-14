//! Feature flags and A/B tests, like Pennant, GrowthBook and Vercel Flags: staff switch features
//! on for everyone or for some (roles, a share of visitors) per site, a `flag` block shows content
//! only while its flag is on, and an `experiment` block shows each counted visitor one of its
//! versions and counts who reaches a goal. No third party is involved and only counts are kept.
//! Off with `FEATURE_FLAGS_ENABLED=false`, removed with `npm run module:remove feature_flags`.

pub mod admin;
pub mod blocks;
pub mod flags;
pub mod models;
pub mod results;
pub mod site;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::http::MiddlewareGroup;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::models::Permission;
use cms_kernel::modules::{Extensions, Module, SectionFuture};
use cms_kernel::support::i18n::Bundle;
use cms_module_pages::hooks::{Block, BlockType, PageHooks};

pub use flags::active;

pub static MODULE: FeatureFlags = FeatureFlags;

pub struct FeatureFlags;

/// Staff need this to change flags and experiments; admins hold it already.
pub const MANAGE: Permission = Permission::Module("feature_flags.manage");

#[derive(Debug, Clone, Section)]
pub struct FeatureFlagsConfig {
    /// Whether flags and experiments work. Off, every flag is off and every experiment shows its
    /// first version.
    #[env("FEATURE_FLAGS_ENABLED", default = true)]
    pub enabled: bool,
}

pub(crate) fn enabled() -> bool {
    laravel::config().section::<FeatureFlagsConfig>().enabled
}

const BLOCKS: &[Block] = &[
    Block {
        kind: "flag",
        render: blocks::flag,
        classes: &[("div", &["feature_flags-flag"])],
    },
    Block {
        kind: "experiment",
        render: blocks::experiment,
        classes: &[("div", &["feature_flags-experiment", "feature_flags-version"])],
    },
];

impl Module for FeatureFlags {
    fn name(&self) -> &'static str {
        "feature_flags"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<FeatureFlagsConfig>().enabled
    }

    /// Experiment results are counted as visitors convert.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &["experiment_results"]
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn PageHooks>(self);
    }

    /// A visitor's flags and experiment buckets are on every page, so cached pages are kept per
    /// combination of them.
    fn page_variant(&self) -> cms_kernel::modules::VariantFuture<'_> {
        Box::pin(async {
            let flags = flags::site_props().await?;
            if flags.flags.is_empty() && flags.experiments.is_empty() {
                return Ok(None);
            }

            Ok(Some(serde_json::to_string(&flags)?))
        })
    }

    fn web_middleware(&self) -> MiddlewareGroup {
        MiddlewareGroup::new().with(flags::identify)
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route
                .prefix("/feature-flags")
                .middleware(Throttle::per_minute(30).bucket("experiments"))
                .group(|route| {
                    route.post("/views", site::views::store);
                    route.post("/conversions", site::conversions::store);
                });
        }
        if role.serves_admin() {
            route
                .prefix("/admin/feature-flags")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(MANAGE),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::index);
                    route.get("/flags/create", admin::flags::create);
                    route.post("/flags", admin::flags::store);
                    route.get("/flags/{feature_flag}/edit", admin::flags::edit);
                    route.put("/flags/{feature_flag}", admin::flags::update);
                    route.delete("/flags/{feature_flag}", admin::flags::destroy);
                    route.get("/experiments/create", admin::experiments::create);
                    route.post("/experiments", admin::experiments::store);
                    route.get("/experiments/{experiment}", admin::experiments::show);
                    route.delete("/experiments/{experiment}", admin::experiments::destroy);
                    route.post("/experiments/{experiment}/winner", admin::winners::store);
                });
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(MANAGE, "Manage feature flags and experiments")]
    }

    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": enabled() })),
            Bundle::Site => None,
        }
    }

    fn shared_props<'a>(&'a self, bundle: Bundle, _locale: &'a str) -> SectionFuture<'a> {
        Box::pin(async move {
            match bundle {
                Bundle::Site => Ok(Some(serde_json::to_value(flags::site_props().await?)?)),
                Bundle::Admin => Ok(None),
            }
        })
    }
}

impl PageHooks for FeatureFlags {
    fn blocks(&self) -> &'static [Block] {
        BLOCKS
    }

    fn block_types(&self) -> Vec<BlockType> {
        vec![
            BlockType::new("flag", "Shown while a flag is on")
                .icon("i-lucide-toggle-right")
                .example("key: new-pricing\nShown only while the flag is on."),
            BlockType::new("experiment", "A/B test")
                .icon("i-lucide-split")
                .example("key: hero\n---\n## The first version\n---\n## The second version"),
        ]
    }
}
