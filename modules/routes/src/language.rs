//! Languages in addresses, from `.env`: a prefix for the default language too
//! (`ROUTES_LANGUAGE_PREFIX=all`), other names than the codes (`ROUTES_LANGUAGE_NAMES=ja:jp`), and
//! the interface following the language an address names (`ROUTES_ADDRESS_LANGUAGE`). The pages
//! module builds and serves every address with these (`support::addresses`), so an old form of an
//! address (`/ja/…` after `ja` became `jp`, or `/pages/…` once every language has a prefix)
//! redirects to the current one.

use laravel::cache;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use cms_kernel::config::cms::AppRole;
use cms_kernel::support::{content_cache, i18n};
use cms_module_pages::support::addresses::{self, LanguageAddresses};
use cms_module_pages::support::content_types;

use crate::RoutesConfig;

/// First parts of addresses a language name can't take, besides the content types' prefixes and
/// the other languages' codes.
const RESERVED: [&str; 3] = ["admin", "api", "tags"];

/// The rules the pages module builds addresses with. Names with a problem (see [`problems`]) are
/// left out, so a mistake in `.env` never breaks addresses.
pub fn rules(config: &RoutesConfig) -> LanguageAddresses {
    LanguageAddresses {
        prefix_default: config.language_prefix.trim() == "all",
        names: names(config).0,
    }
}

/// What's wrong with the language settings, for `doctor` and Admin → System.
pub fn problems(config: &RoutesConfig) -> Vec<String> {
    let mut problems = Vec::new();
    if !matches!(config.language_prefix.trim(), "others" | "all") {
        problems.push(format!(
            "ROUTES_LANGUAGE_PREFIX={} isn't `others` or `all`, so only other languages than the default have a prefix.",
            config.language_prefix
        ));
    }
    problems.extend(names(config).1);

    problems
}

/// The valid `(code, name)` pairs of `ROUTES_LANGUAGE_NAMES`, and a problem for each other one.
fn names(config: &RoutesConfig) -> (Vec<(String, String)>, Vec<String>) {
    let languages = i18n::locales();
    let mut taken: Vec<String> = content_types::all()
        .iter()
        .map(|kind| kind.prefix.to_owned())
        .chain(RESERVED.iter().map(|word| (*word).to_owned()))
        .collect();

    names_with(&config.language_names, &languages.supported(), &mut taken)
}

fn names_with(setting: &str, supported: &[String], taken: &mut Vec<String>) -> (Vec<(String, String)>, Vec<String>) {
    let mut names: Vec<(String, String)> = Vec::new();
    let mut problems = Vec::new();

    for entry in setting.split(',').map(str::trim).filter(|entry| !entry.is_empty()) {
        let Some((code, name)) = entry.split_once(':').map(|(code, name)| (code.trim(), name.trim())) else {
            problems.push(format!(
                "ROUTES_LANGUAGE_NAMES: `{entry}` isn't `code:name`, such as `ja:jp`."
            ));
            continue;
        };
        let problem = if !supported.iter().any(|language| language == code) {
            Some(format!("`{code}` isn't one of the site's languages (APP_LOCALES)."))
        } else if names.iter().any(|(named, _)| named == code) {
            Some(format!("`{code}` is given a name twice."))
        } else if !is_name(name) {
            Some(format!(
                "`{name}` must be 2 to 20 lowercase letters, digits and dashes, starting and ending with a letter or digit."
            ))
        } else if names.iter().any(|(_, other)| other == name) {
            Some(format!("`{name}` names two languages."))
        } else if supported.iter().any(|language| language == name && language != code) {
            Some(format!("`{name}` is another language's code."))
        } else if taken.iter().any(|word| word == name) {
            Some(format!(
                "`{name}` is already the start of other addresses (a content type's or the admin's)."
            ))
        } else {
            None
        };

        match problem {
            Some(problem) => problems.push(format!("ROUTES_LANGUAGE_NAMES: {problem}")),
            None => {
                taken.push(name.to_owned());
                names.push((code.to_owned(), name.to_owned()));
            }
        }
    }

    (names, problems)
}

fn is_name(name: &str) -> bool {
    let edges_ok =
        name.starts_with(|c: char| c.is_ascii_alphanumeric()) && name.ends_with(|c: char| c.is_ascii_alphanumeric());
    (2..=20).contains(&name.len())
        && edges_ok
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Shows the interface in the language an item's address names (`/jp/pages/about` → Japanese), for
/// that request only. Addresses without a language part keep the visitor's choice.
#[middleware]
pub async fn address_language(request: Request, next: Next) -> Response {
    let role = AppRole::current();
    let applies = crate::enabled()
        && laravel::config().section::<RoutesConfig>().address_language
        && role.serves_site()
        && !role.is_admin_path(request.path());
    if applies && let Some(locale) = language_of(request.path()) {
        i18n::use_address_language(&locale);
    }

    next.run(request).await
}

/// The language a content item's address names in its first part: `/jp/blog/launch` → `ja`.
fn language_of(path: &str) -> Option<String> {
    let mut parts = path.trim_start_matches('/').split('/');
    let locale = addresses::locale_of(parts.next()?)?;
    content_types::by_prefix(parts.next()?)?;
    parts.next().filter(|address| !address.is_empty())?;

    Some(locale)
}

/// The cache keeps built addresses (language links, lists, the sitemap) for hours. When the
/// language rules changed since the last start, every site's cached content is marked out of date,
/// so the new addresses show at once. Before `migrate` the cache may not exist yet; that's fine.
pub async fn forget_old_addresses() {
    const KEY: &str = "routes:language-rules";

    let rules = rules(laravel::config().section::<RoutesConfig>());
    let now = format!("{}|{:?}", rules.prefix_default, rules.names);
    let before: Option<String> = cache::get(KEY).await.ok().flatten();
    if before.as_deref() == Some(now.as_str()) {
        return;
    }

    // The first start has nothing cached with other rules.
    let refreshed = match before {
        Some(_) => content_cache::changed_on_every_site().await,
        None => Ok(()),
    };
    match refreshed {
        Ok(()) => {
            if let Err(error) = cache::put(KEY, now, 3650.days()).await {
                tracing::debug!(%error, "the address rules couldn't be remembered");
            }
        }
        Err(error) => tracing::warn!(%error, "cached addresses couldn't be marked out of date"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn supported() -> Vec<String> {
        vec!["en".to_owned(), "ja".to_owned(), "zh".to_owned()]
    }

    fn check(setting: &str) -> (Vec<(String, String)>, Vec<String>) {
        let mut taken = vec!["pages".to_owned(), "blog".to_owned(), "admin".to_owned()];
        names_with(setting, &supported(), &mut taken)
    }

    #[test]
    fn routes_1_language_names_are_read_from_code_name_pairs() {
        let (names, problems) = check(" ja:jp , zh : cn ");
        assert_eq!(
            names,
            [("ja".to_owned(), "jp".to_owned()), ("zh".to_owned(), "cn".to_owned())]
        );
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(check(""), (Vec::new(), Vec::new()));
    }

    #[test]
    fn routes_2_a_name_that_would_break_addresses_is_left_out() {
        for (setting, problem) in [
            ("jp", "isn't `code:name`"),
            ("fr:france", "isn't one of the site's languages"),
            ("ja:jp,ja:nihon", "given a name twice"),
            ("ja:J P", "must be 2 to 20"),
            ("ja:j", "must be 2 to 20"),
            ("ja:-jp", "must be 2 to 20"),
            ("ja:jp,zh:jp", "names two languages"),
            ("ja:zh", "another language's code"),
            ("ja:blog", "already the start of other addresses"),
            ("ja:admin", "already the start of other addresses"),
        ] {
            let (_, problems) = check(setting);
            assert_eq!(problems.len(), 1, "{setting}: {problems:?}");
            assert!(problems[0].contains(problem), "{setting}: {problems:?}");
        }
        // The valid ones still apply.
        let (names, _) = check("ja:jp,zh:jp");
        assert_eq!(names, [("ja".to_owned(), "jp".to_owned())]);
        // A language may keep its own code as its name.
        assert!(check("ja:ja").1.is_empty());
    }
}
