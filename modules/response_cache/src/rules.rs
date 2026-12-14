//! What a site caches: staff choose the routes under Admin → Settings → Response cache, and how
//! long a page may stay cached at most. Stored per site in `settings` (`response_cache.*`).

use std::collections::BTreeMap;

use laravel::db;
use laravel::validation::{Field, Message, RuleError, ValidationRule};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use cms_kernel::config::cms::AppRole;
use cms_kernel::support::settings;

const PREFIX: &str = "response_cache.";

/// The longest a page may stay cached, in minutes (a week).
pub const LONGEST_LIFETIME: i64 = 7 * 24 * 60;
/// The most routes a site may list.
pub const MOST_ROUTES: usize = 100;
/// The most query parameters a site may allow.
pub const MOST_PARAMETERS: usize = 20;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "ResponseCacheRules")]
pub struct Rules {
    /// Whether this site caches pages at all.
    pub on: bool,
    /// The route patterns cached, as they're registered (`/blog/{*path}`).
    pub routes: Vec<String>,
    /// The longest a page stays cached, in minutes, even when nothing changes.
    #[ts(type = "number")]
    pub lifetime: i64,
    /// The most pages kept for one version of the data, so odd addresses can't fill the cache.
    #[ts(type = "number")]
    pub max_pages: i64,
    /// Query parameters a cached page may have (`page`); an address with any other isn't cached.
    pub parameters: Vec<String>,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            on: false,
            routes: Vec::new(),
            lifetime: 24 * 60,
            max_pages: 5000,
            parameters: vec!["page".to_owned()],
        }
    }
}

#[derive(db::FromRow)]
struct Row {
    key: String,
    value: String,
}

impl Rules {
    /// The current site's rules.
    pub async fn of_site() -> laravel::Result<Self> {
        let rows: Vec<Row> = settings::on_site()
            // `_` matches any character here; the prefix check below is exact.
            .filter(db::col("key").like(format!("{PREFIX}%")))
            .get()
            .await?;
        let stored: BTreeMap<&str, &str> = rows
            .iter()
            .filter_map(|row| Some((row.key.strip_prefix(PREFIX)?, row.value.as_str())))
            .collect();

        let mut rules = Self::default();
        if let Some(on) = stored.get("on") {
            rules.on = *on == "1";
        }
        if let Some(routes) = stored.get("routes") {
            rules.routes = lines(routes);
        }
        if let Some(lifetime) = stored.get("lifetime").and_then(|value| value.parse().ok()) {
            rules.lifetime = lifetime;
        }
        if let Some(max_pages) = stored.get("max_pages").and_then(|value| value.parse().ok()) {
            rules.max_pages = max_pages;
        }
        if let Some(parameters) = stored.get("parameters") {
            rules.parameters = lines(parameters);
        }

        // Rules saved by an older version, or by hand, are held to today's limits.
        Ok(rules.checked().unwrap_or_default())
    }

    /// Stores these rules for the current site.
    pub async fn save(&self) -> laravel::Result<()> {
        let values = [
            ("on", if self.on { "1".to_owned() } else { "0".to_owned() }),
            ("routes", self.routes.join("\n")),
            ("lifetime", self.lifetime.to_string()),
            ("max_pages", self.max_pages.to_string()),
            ("parameters", self.parameters.join("\n")),
        ];
        for (key, value) in values {
            settings::put(&format!("{PREFIX}{key}"), &value).await?;
        }

        Ok(())
    }

    /// The rules tidied (duplicates and blank lines dropped), or why they can't be used, by field.
    pub fn checked(mut self) -> Result<Self, BTreeMap<&'static str, String>> {
        let mut errors = BTreeMap::new();

        self.routes = unique(self.routes);
        if let Some(problem) = routes_problem(&self.routes) {
            errors.insert("routes", problem.to_string());
        }
        self.parameters = unique(self.parameters);
        if let Some(problem) = parameters_problem(&self.parameters) {
            errors.insert("parameters", problem.to_string());
        }
        if !(1..=LONGEST_LIFETIME).contains(&self.lifetime) {
            errors.insert("lifetime", format!("Choose from 1 to {LONGEST_LIFETIME} minutes."));
        }
        if !(10..=100_000).contains(&self.max_pages) {
            errors.insert("max_pages", "Choose from 10 to 100,000 pages.".to_owned());
        }

        match errors.is_empty() {
            true => Ok(self),
            false => Err(errors),
        }
    }

    /// Whether pages of the route `pattern` are cached.
    pub fn caches(&self, pattern: &str) -> bool {
        self.on && self.routes.iter().any(|route| route == pattern)
    }

    /// Whether a query string has only parameters these rules allow. Long ones never do.
    pub fn allows_query(&self, query: &str) -> bool {
        query.len() <= 256
            && query.split('&').filter(|pair| !pair.is_empty()).all(|pair| {
                let name = pair.split_once('=').map_or(pair, |(name, _)| name);
                self.parameters.iter().any(|allowed| allowed == name)
            })
    }
}

/// The routes modules offer to cache, without duplicates, in their order.
pub fn offered() -> Vec<String> {
    unique(cms_kernel::modules::cacheable_routes())
}

fn lines(value: &str) -> Vec<String> {
    value
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

fn unique(values: Vec<String>) -> Vec<String> {
    let mut seen = Vec::new();
    for value in values {
        let value = value.trim().to_owned();
        if !value.is_empty() && !seen.contains(&value) {
            seen.push(value);
        }
    }

    seen
}

/// Why a list of routes or parameters can't be used: a message with one placeholder.
pub struct Problem {
    template: &'static str,
    placeholder: &'static str,
    value: String,
}

impl Problem {
    fn new(template: &'static str, placeholder: &'static str, value: impl ToString) -> Self {
        Self {
            template,
            placeholder,
            value: value.to_string(),
        }
    }

    /// As a validation message, which leaves the value's own text alone (`/:id` stays `/:id`).
    fn message(self) -> Message {
        Message::new(self.template).with(self.placeholder, self.value)
    }
}

impl std::fmt::Display for Problem {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let placeholder = format!(":{}", self.placeholder);
        formatter.write_str(&self.template.replace(&placeholder, &self.value))
    }
}

/// Why `routes` (already tidied) can't be cached, if they can't. The admin panel's are checked
/// where the app's role is known (`Routes`, and `serve`).
pub fn routes_problem(routes: &[String]) -> Option<Problem> {
    if routes.len() > MOST_ROUTES {
        return Some(Problem::new("List at most :count routes.", "count", MOST_ROUTES));
    }
    let route = routes.iter().find(|route| !is_route(route))?;

    Some(Problem::new(
        "“:route” isn't a public route: start it with /, without spaces or a query.",
        "route",
        route,
    ))
}

/// Why `parameters` (already tidied) can't be allowed, if they can't.
pub fn parameters_problem(parameters: &[String]) -> Option<Problem> {
    if parameters.len() > MOST_PARAMETERS {
        return Some(Problem::new(
            "Allow at most :count parameters.",
            "count",
            MOST_PARAMETERS,
        ));
    }
    let parameter = parameters.iter().find(|parameter| !is_parameter(parameter))?;

    Some(Problem::new(
        "“:parameter” isn't a parameter name: use letters, digits, - and _.",
        "parameter",
        parameter,
    ))
}

/// The list of routes in the rules form: `#[validate(Routes)]`.
pub struct Routes;

impl ValidationRule for Routes {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let routes = unique(strings(field));
        if let Some(problem) = routes_problem(&routes) {
            return Err(field.reject(problem.message()));
        }
        // Asked as of the site: on the admin service every path is the admin's.
        match routes.iter().find(|route| AppRole::All.is_admin_path(route)) {
            Some(route) => Err(field.reject(
                Message::new("“:route” is in the admin panel, which is never cached.").with("route", route.as_str()),
            )),
            None => Ok(()),
        }
    }
}

/// The list of query parameters in the rules form: `#[validate(Parameters)]`.
pub struct Parameters;

impl ValidationRule for Parameters {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match parameters_problem(&unique(strings(field))) {
            Some(problem) => Err(field.reject(problem.message())),
            None => Ok(()),
        }
    }
}

/// A list field's text items; anything else is the field type's to refuse.
fn strings(field: &Field<'_>) -> Vec<String> {
    field
        .value
        .and_then(|value| value.as_array())
        .unwrap_or_default()
        .iter()
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect()
}

/// A route pattern: `/`, `/blog/{*path}`.
fn is_route(route: &str) -> bool {
    route.starts_with('/')
        && route.len() <= 200
        && !route.contains(|character: char| character.is_whitespace() || matches!(character, '?' | '#'))
}

fn is_parameter(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 40
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> Rules {
        Rules {
            on: true,
            routes: vec!["/blog/{*path}".into()],
            ..Rules::default()
        }
    }

    #[test]
    fn only_listed_routes_are_cached_and_only_when_on() {
        assert!(rules().caches("/blog/{*path}"));
        assert!(!rules().caches("/pages/{*path}"));
        assert!(!Rules { on: false, ..rules() }.caches("/blog/{*path}"));
    }

    #[test]
    fn only_allowed_parameters_may_be_in_the_query() {
        let rules = rules();
        assert!(rules.allows_query(""));
        assert!(rules.allows_query("page=2"));
        assert!(rules.allows_query("page"));
        assert!(!rules.allows_query("page=2&utm_source=x"));
        assert!(!rules.allows_query("preview=abc"));
        assert!(!rules.allows_query(&format!("page={}", "9".repeat(300))));
    }

    #[test]
    fn rules_are_tidied_and_held_to_their_limits() {
        let tidied = Rules {
            routes: vec![" /blog ".into(), "/blog".into(), String::new()],
            ..rules()
        }
        .checked()
        .unwrap();
        assert_eq!(tidied.routes, ["/blog"]);

        let errors = Rules {
            routes: vec!["blog".into()],
            parameters: vec!["a b".into()],
            lifetime: 0,
            max_pages: 5,
            ..rules()
        }
        .checked()
        .unwrap_err();
        assert_eq!(
            errors.keys().copied().collect::<Vec<_>>(),
            ["lifetime", "max_pages", "parameters", "routes"]
        );

        for route in ["/blog?x=1", "/a b", &format!("/{}", "a".repeat(200))] {
            assert!(
                Rules {
                    routes: vec![route.to_owned()],
                    ..rules()
                }
                .checked()
                .is_err(),
                "{route}"
            );
        }
    }
}
