//! Who the visitor is, as far as flags and experiments go, and what's on for them.
//!
//! Signed-in people are their account. A guest counts only after agreeing to analytics in the
//! consent banner, as the random ID in its cookie; everyone else sees what's on for everyone, and
//! an experiment's first version. Each visitor and flag (or experiment) draw one number from 0 to
//! 9,999, the same every time, so a rollout to 20% stays with the same visitors as it grows.

use std::collections::BTreeMap;

use laravel::auth::Auth;
use laravel::cache;
use laravel::db::{self, col};
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ts_rs::TS;

use cms_kernel::models::{Permission, User};
use cms_kernel::support::bots::is_bot;
use cms_kernel::support::sites;

const VISITOR: &str = "feature_flags.visitor";
const ROLE: &str = "feature_flags.role";
const STAFF: &str = "feature_flags.staff";
const CONSENT_COOKIE: &str = "cms_consent";

/// Notes who's asking, for the flags and props later in the request.
#[middleware]
pub async fn identify(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if !crate::enabled() || request.header("user-agent").is_some_and(is_bot) {
        return Ok(next.run(request).await);
    }
    if let Some(user) = auth.user().await? {
        laravel::context::add_hidden(VISITOR, format!("u{}", user.id));
        laravel::context::add_hidden(ROLE, user.role.clone());
        laravel::context::add_hidden(STAFF, user.can_do(Permission::AdminAccess).await?);
    } else if let Some(visitor) = request.cookie(CONSENT_COOKIE).as_deref().and_then(consented_visitor) {
        laravel::context::add_hidden(VISITOR, format!("v{visitor}"));
    }

    Ok(next.run(request).await)
}

/// The random ID in the consent module's cookie (`<version>.<analytics><marketing>.<id>`, left
/// unencrypted for its script), when the visitor agreed to analytics.
pub fn consented_visitor(value: &str) -> Option<String> {
    let value = value.replace("%2E", ".").replace("%2e", ".");
    let mut parts = value.split('.');
    let (_version, choices, id) = (parts.next()?, parts.next()?, parts.next()?);
    let valid = id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-');

    (choices.starts_with('1') && valid).then(|| id.to_ascii_lowercase())
}

/// The visitor, when they count: signed in, or a guest who agreed to analytics.
pub fn visitor() -> Option<String> {
    laravel::context::get_hidden(VISITOR)
}

/// Whether the visitor is staff, whose visits experiments don't count.
pub fn is_staff() -> bool {
    laravel::context::get_hidden(STAFF).unwrap_or(false)
}

/// The visitor's number for `key`, from 0 to 9,999.
pub fn bucket(key: &str, visitor: &str) -> u32 {
    let hash = Sha256::digest(format!("{key}:{visitor}"));
    u32::from_be_bytes([hash[0], hash[1], hash[2], hash[3]]) % 10_000
}

/// What the site keeps in memory of its flags and experiments.
#[derive(Clone, Serialize, Deserialize)]
pub struct Rules {
    flags: Vec<FlagRule>,
    experiments: Vec<ExperimentRule>,
}

#[derive(Clone, Serialize, Deserialize)]
struct FlagRule {
    key: String,
    state: String,
    roles: Vec<String>,
    percent: u32,
}

#[derive(Clone, Serialize, Deserialize)]
struct ExperimentRule {
    key: String,
    goal: String,
    winner: Option<i32>,
}

fn cache_key() -> String {
    format!("feature_flags:{}", sites::current_id())
}

/// The site's rules, cached until staff change them.
pub async fn rules() -> laravel::Result<Rules> {
    cache::remember(&cache_key(), 1.hour(), async || {
        let site = sites::current_id();
        let flags: Vec<(String, String, String, i64)> = db::table("feature_flags")
            .filter(col("site_id").eq(site))
            .select(("key", "state", "roles", "percent"))
            .get()
            .await?;
        let experiments: Vec<(String, String, Option<i64>)> = db::table("experiments")
            .filter(col("site_id").eq(site))
            .select(("key", "goal", "winner"))
            .get()
            .await?;

        Ok(Rules {
            flags: flags
                .into_iter()
                .map(|(key, state, roles, percent)| FlagRule {
                    key,
                    state,
                    roles: roles
                        .split(',')
                        .map(str::trim)
                        .filter(|r| !r.is_empty())
                        .map(str::to_owned)
                        .collect(),
                    percent: percent.clamp(0, 100) as u32,
                })
                .collect(),
            experiments: experiments
                .into_iter()
                .map(|(key, goal, winner)| ExperimentRule {
                    key,
                    goal,
                    winner: winner.map(|w| w as i32),
                })
                .collect(),
        })
    })
    .await
}

/// Forgets the cached rules, after staff change a flag or an experiment.
pub async fn changed() -> laravel::Result<()> {
    cache::forget(&cache_key()).await?;
    Ok(())
}

impl FlagRule {
    fn active(&self, visitor: Option<&str>, role: Option<&str>) -> bool {
        match self.state.as_str() {
            "on" => true,
            "some" => {
                role.is_some_and(|role| self.roles.iter().any(|r| r == role))
                    || visitor.is_some_and(|visitor| bucket(&self.key, visitor) < self.percent * 100)
            }
            _ => false,
        }
    }
}

/// Whether the flag `key` is on for the current visitor. A flag nobody created is off, and so is
/// every flag while the module is off.
pub async fn active(key: &str) -> laravel::Result<bool> {
    if !crate::enabled() {
        return Ok(false);
    }
    let rules = rules().await?;
    let role: Option<String> = laravel::context::get_hidden(ROLE);

    Ok(rules
        .flags
        .iter()
        .find(|flag| flag.key == key)
        .is_some_and(|flag| flag.active(visitor().as_deref(), role.as_deref())))
}

/// `modules.feature_flags` on the site: each flag's value for this visitor, and for each
/// experiment their number (when they count), its goal and the version kept once it ended.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct SiteFlags {
    pub flags: BTreeMap<String, bool>,
    pub experiments: BTreeMap<String, SiteExperiment>,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct SiteExperiment {
    pub bucket: Option<u32>,
    pub goal: String,
    pub winner: Option<i32>,
}

pub async fn site_props() -> laravel::Result<SiteFlags> {
    let rules = rules().await?;
    let visitor = visitor();
    let role: Option<String> = laravel::context::get_hidden(ROLE);

    Ok(SiteFlags {
        flags: rules
            .flags
            .iter()
            .map(|flag| (flag.key.clone(), flag.active(visitor.as_deref(), role.as_deref())))
            .collect(),
        experiments: rules
            .experiments
            .into_iter()
            .map(|experiment| {
                let bucket = visitor.as_deref().map(|visitor| bucket(&experiment.key, visitor));
                (
                    experiment.key,
                    SiteExperiment {
                        bucket,
                        goal: experiment.goal,
                        winner: experiment.winner,
                    },
                )
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_visitor_keeps_their_number_and_rollouts_grow_from_it() {
        assert_eq!(bucket("hero", "v1"), bucket("hero", "v1"));
        let rule = |percent| FlagRule {
            key: "beta".into(),
            state: "some".into(),
            roles: vec!["editor".into()],
            percent,
        };
        let visitors: Vec<String> = (0..1000).map(|n| format!("v{n}")).collect();
        let on = |percent| visitors.iter().filter(|v| rule(percent).active(Some(v), None)).count();
        assert!((150..250).contains(&on(20)), "{}", on(20));
        assert!(
            visitors
                .iter()
                .all(|v| !rule(20).active(Some(v), None) || rule(50).active(Some(v), None))
        );
        assert!(rule(0).active(None, Some("editor")));
        assert!(!rule(100).active(None, None), "nobody to count, nothing on");
    }

    #[test]
    fn only_visitors_who_agreed_to_analytics_are_known() {
        let id = "0f8fad5b-d9cb-469f-a165-70867728950e";
        assert_eq!(consented_visitor(&format!("v3.10.{id}")).as_deref(), Some(id));
        assert_eq!(consented_visitor(&format!("v3%2E11%2E{id}")).as_deref(), Some(id));
        assert_eq!(consented_visitor(&format!("v3.01.{id}")), None);
        assert_eq!(consented_visitor("v3.10.not-an-id"), None);
        assert_eq!(consented_visitor(""), None);
    }
}
