//! How addresses name languages. By default the default language has no prefix (`/pages/about`)
//! and the others have their code (`/ja/pages/about`). A module can prefix every language or give
//! one another name (`/jp/…`) through [`PageHooks::language_addresses`](crate::hooks::PageHooks),
//! as the routes module does. Every address the site builds and every one it serves goes through
//! here, so links, the sitemap, `hreflang` and redirects always agree.

use cms_kernel::support::i18n;

/// A module's rules for the first part of addresses.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LanguageAddresses {
    /// Whether the default language has a prefix too (`/en/pages/about`).
    pub prefix_default: bool,
    /// `(locale, name)` pairs: the name addresses use for the language instead of its code.
    pub names: Vec<(String, String)>,
}

fn rules() -> LanguageAddresses {
    crate::hooks::language_addresses().unwrap_or_default()
}

/// The first part of addresses in `locale` (empty means the default language), or `None` when
/// they have no prefix.
pub fn segment(locale: &str) -> Option<String> {
    segment_with(&rules(), locale, &i18n::locales().content_default())
}

/// The language an address's first part names: a language's name in addresses, or its code.
pub fn locale_of(segment: &str) -> Option<String> {
    let languages = i18n::locales();
    locale_of_with(&rules(), segment, &languages.supported())
}

/// `/{prefix}/{address}`, with the language's part in front when it has one.
pub fn path(locale: &str, prefix: &str, address: &str) -> String {
    match segment(locale) {
        Some(segment) => format!("/{segment}/{prefix}/{address}"),
        None => format!("/{prefix}/{address}"),
    }
}

fn segment_with(rules: &LanguageAddresses, locale: &str, default: &str) -> Option<String> {
    let locale = if locale.is_empty() { default } else { locale };
    if locale == default && !rules.prefix_default {
        return None;
    }

    let named = rules.names.iter().find(|(code, _)| code == locale);
    Some(named.map_or(locale, |(_, name)| name.as_str()).to_owned())
}

fn locale_of_with(rules: &LanguageAddresses, segment: &str, supported: &[String]) -> Option<String> {
    rules
        .names
        .iter()
        .find(|(_, name)| name == segment)
        .map(|(code, _)| code.clone())
        .or_else(|| supported.iter().find(|code| *code == segment).cloned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn supported() -> Vec<String> {
        vec!["en".to_owned(), "ja".to_owned()]
    }

    #[test]
    fn addresses_1_by_default_only_other_languages_have_a_prefix() {
        let rules = LanguageAddresses::default();
        assert_eq!(segment_with(&rules, "", "en"), None);
        assert_eq!(segment_with(&rules, "en", "en"), None);
        assert_eq!(segment_with(&rules, "ja", "en"), Some("ja".to_owned()));
        assert_eq!(locale_of_with(&rules, "ja", &supported()), Some("ja".to_owned()));
        assert_eq!(locale_of_with(&rules, "en", &supported()), Some("en".to_owned()));
        assert_eq!(locale_of_with(&rules, "fr", &supported()), None);
    }

    #[test]
    fn addresses_2_languages_can_have_names_and_the_default_a_prefix() {
        let rules = LanguageAddresses {
            prefix_default: true,
            names: vec![("ja".to_owned(), "jp".to_owned())],
        };
        assert_eq!(segment_with(&rules, "", "en"), Some("en".to_owned()));
        assert_eq!(segment_with(&rules, "ja", "en"), Some("jp".to_owned()));
        assert_eq!(locale_of_with(&rules, "jp", &supported()), Some("ja".to_owned()));
        // The code still names the language, so old links can be sent to the new name.
        assert_eq!(locale_of_with(&rules, "ja", &supported()), Some("ja".to_owned()));
    }
}
