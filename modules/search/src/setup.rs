//! A dedicated search engine, ready in one step: `search:setup` creates the indexes with their
//! settings and fills them from the database, and `checks` reports the settings that would leave a
//! Meilisearch index open to anyone or send its key unencrypted.

use std::net::IpAddr;

use laravel::config::search::{EngineConfig, Search};
use laravel::console::{Console, command};
use laravel::http::client;
use laravel::prelude::*;
use url::{Host, Url};

use cms_kernel::modules::Check;
use cms_kernel::support::public_urls;

/// What `search:setup` runs, in order. The indexes and their settings come first, because
/// Meilisearch refuses the site and language filters `/search` uses until they exist.
pub const STEPS: [&[&str]; 3] = [
    &["search:index"],
    &["search:import", "Page"],
    &["search:import", "PageTranslation"],
];

/// Creates the search indexes with their settings and fills them with the live pages, so a
/// dedicated engine (`SEARCH_ENGINE=meilisearch`) works at once. Safe to run on every deploy.
#[command("search:setup")]
pub async fn setup(console: &mut Console) -> laravel::Result<()> {
    let search = laravel::config().section::<Search>().clone();
    match &search.engine {
        EngineConfig::Database | EngineConfig::Discard => {
            console
                .info("SEARCH_ENGINE keeps no index of its own (database or discard), so there's nothing to set up.");
            return Ok(());
        }
        EngineConfig::Meilisearch(meilisearch) => reachable(&meilisearch.host).await?,
        _ => {}
    }

    for step in STEPS {
        console.info(format!("Running `{}`…", step.join(" ")));
        run_self(step).await?;
    }
    console.success("Search is set up: the indexes exist and hold every live page.");

    Ok(())
}

/// Meilisearch's `/health` answers without a key, so a wrong host fails here with a clear message
/// instead of halfway through an import.
async fn reachable(host: &str) -> laravel::Result<()> {
    client::get(format!("{}/health", host.trim_end_matches('/')))
        .timeout(10.seconds())
        .ensure_successful()
        .await
        .map(|_| ())
        .map_err(|_| {
            laravel::Error::msg(format!(
                "Meilisearch at {} didn't answer. Is it running, and is MEILISEARCH_HOST right?",
                origin(host)
            ))
        })
}

/// The framework's own commands, run by this binary, so the index settings come from the models'
/// `#[search]` marks exactly as `search:index` derives them.
async fn run_self(arguments: &'static [&'static str]) -> laravel::Result<()> {
    let status = tokio::task::spawn_blocking(move || {
        std::process::Command::new(std::env::current_exe()?)
            .args(arguments)
            .status()
    })
    .await
    .map_err(|error| laravel::Error::msg(error.to_string()))?
    .map_err(|error| laravel::Error::msg(error.to_string()))?;

    match status.success() {
        true => Ok(()),
        false => Err(laravel::Error::msg(format!(
            "`{}` failed, so search isn't set up.",
            arguments.join(" ")
        ))),
    }
}

/// Meilisearch settings that would expose the index or its key.
pub fn checks(search: &Search, production: bool) -> Vec<Check> {
    let EngineConfig::Meilisearch(meilisearch) = &search.engine else {
        return Vec::new();
    };

    let mut checks = Vec::new();
    match &meilisearch.key {
        None if production => checks.push(Check::warning(
            "SEARCH_ENGINE=meilisearch without MEILISEARCH_KEY: a Meilisearch server without a master key lets \
             anyone who reaches it read and change the index. Give it a master key and set MEILISEARCH_KEY.",
        )),
        Some(key) if production && key.len() < 16 => checks.push(Check::warning(
            "MEILISEARCH_KEY is shorter than 16 bytes, and Meilisearch refuses such a master key in production. \
             Use a long random one.",
        )),
        _ => {}
    }
    if meilisearch.key.is_some() && sends_in_the_clear(&meilisearch.host) {
        checks.push(Check::warning(format!(
            "MEILISEARCH_HOST={} is plain http to a public address, so MEILISEARCH_KEY travels unencrypted. \
             Use https://, or reach Meilisearch over a private network.",
            origin(&meilisearch.host)
        )));
    }

    checks
}

/// The scheme, host and port of `host`, for messages: a password written into the address stays
/// out of logs and Admin → System.
fn origin(host: &str) -> String {
    Url::parse(host)
        .map(|url| url.origin().ascii_serialization())
        .unwrap_or_else(|_| "(MEILISEARCH_HOST isn't a URL)".to_owned())
}

/// Whether `host` is an `http://` address outside this machine and its private network. Service
/// names without a dot (`meilisearch` in Docker Compose) and `.internal` or `.local` names are
/// private.
fn sends_in_the_clear(host: &str) -> bool {
    let Ok(url) = Url::parse(host) else {
        return false;
    };
    if url.scheme() != "http" {
        return false;
    }

    match url.host() {
        Some(Host::Domain(domain)) => {
            let domain = domain.trim_end_matches('.').to_ascii_lowercase();
            let private = domain == "localhost"
                || !domain.contains('.')
                || [".localhost", ".internal", ".local", ".lan", ".home.arpa"]
                    .iter()
                    .any(|suffix| domain.ends_with(suffix));
            !private
        }
        Some(Host::Ipv4(ip)) => public_urls::is_public(IpAddr::V4(ip)),
        Some(Host::Ipv6(ip)) => public_urls::is_public(IpAddr::V6(ip)),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use laravel::config::Env;

    use super::*;

    fn search(pairs: &[(&str, &str)]) -> Search {
        Search::from_env(&Env::from_iter(pairs.iter().copied()))
    }

    fn meilisearch(host: &str, key: &str) -> Search {
        search(&[
            ("SEARCH_ENGINE", "meilisearch"),
            ("MEILISEARCH_HOST", host),
            ("MEILISEARCH_KEY", key),
        ])
    }

    const LONG_KEY: &str = "a-long-random-master-key";

    #[test]
    fn setup_1_indexes_come_before_the_imports() {
        assert_eq!(STEPS[0], ["search:index"]);
        assert!(STEPS[1..].iter().all(|step| step[0] == "search:import"));
        assert_eq!(STEPS.len(), 3, "every searchable model is imported");
    }

    #[test]
    fn setup_2_other_engines_have_no_checks() {
        assert!(checks(&search(&[]), true).is_empty());
        assert!(checks(&search(&[("SEARCH_ENGINE", "discard")]), true).is_empty());
    }

    #[test]
    fn setup_3_production_needs_a_long_key() {
        let open = checks(&meilisearch("http://meilisearch:7700", ""), true);
        assert_eq!(open.len(), 1);
        assert!(open[0].message.contains("without MEILISEARCH_KEY"));

        let short = checks(&meilisearch("http://meilisearch:7700", "short"), true);
        assert_eq!(short.len(), 1);
        assert!(short[0].message.contains("shorter than 16 bytes"));

        assert!(checks(&meilisearch("http://meilisearch:7700", LONG_KEY), true).is_empty());
        // A local server without a key is how Meilisearch starts in development.
        assert!(checks(&meilisearch("http://localhost:7700", ""), false).is_empty());
    }

    #[test]
    fn setup_4_a_key_never_goes_unencrypted_to_a_public_host() {
        for public in [
            "http://search.example.com",
            "http://93.184.216.34:7700",
            "http://[2606:4700::1111]",
        ] {
            let found = checks(&meilisearch(public, LONG_KEY), false);
            assert_eq!(found.len(), 1, "{public}");
            assert!(found[0].message.contains("travels unencrypted"), "{public}");
        }
        for private in [
            "https://search.example.com",
            "http://meilisearch:7700",
            "http://localhost:7700",
            "http://127.0.0.1:7700",
            "http://10.0.0.5:7700",
            "http://search.railway.internal:7700",
            "http://search.local",
        ] {
            assert!(checks(&meilisearch(private, LONG_KEY), false).is_empty(), "{private}");
        }
    }

    #[test]
    fn setup_5_messages_never_show_a_password_in_the_address() {
        let found = checks(
            &meilisearch("http://admin:hunter22@search.example.com:7700/", LONG_KEY),
            false,
        );
        assert_eq!(found.len(), 1);
        assert!(found[0].message.contains("http://search.example.com:7700"));
        assert!(!found[0].message.contains("hunter22"));
        assert_eq!(origin("not a url"), "(MEILISEARCH_HOST isn't a URL)");
    }
}
