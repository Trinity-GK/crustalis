//! Turning the tag names an author typed into tags: tidied, one per address, created when new.

use laravel::model::create;

use crate::models::Tag;

pub const MAX_PER_PAGE: usize = 10;

/// `Release notes` → `release-notes`. Letters in any script are kept (`お知らせ` stays as it is);
/// everything else separates words.
pub fn slug(name: &str) -> String {
    name.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// The names worth keeping, in order: trimmed, inner spaces collapsed, and one per slug.
pub fn tidy(names: &[String]) -> Vec<String> {
    let mut seen = Vec::new();
    let mut kept = Vec::new();

    for name in names {
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        let slug = slug(&name);
        if slug.is_empty() || seen.contains(&slug) {
            continue;
        }
        seen.push(slug);
        kept.push(name);
    }

    kept.truncate(MAX_PER_PAGE);
    kept
}

/// The IDs of tags with these names, creating the ones that don't exist yet. An existing tag keeps
/// its name, so `rust` and `Rust` are one tag.
pub async fn ids_for(names: &[String]) -> laravel::Result<Vec<u64>> {
    let mut ids = Vec::new();

    for name in tidy(names) {
        let slug = slug(&name);
        let tag = match Tag::on_site().filter(Tag::slug.eq(&slug)).first().await? {
            Some(tag) => tag,
            None => {
                create!(Tag {
                    name: &name,
                    slug: &slug
                })
                .await?
            }
        };
        ids.push(tag.id);
    }

    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::{slug, tidy};

    #[test]
    fn tag_1_names_become_addresses() {
        assert_eq!(slug("Release notes"), "release-notes");
        assert_eq!(slug("  C++ & Rust!  "), "c-rust");
        assert_eq!(slug("お知らせ"), "お知らせ");
        assert_eq!(slug("--"), "");
    }

    #[test]
    fn tag_1_duplicates_and_blanks_are_dropped() {
        let names = ["Rust", " rust ", "", "Release   notes", "!!"].map(String::from);

        assert_eq!(tidy(&names), ["Rust", "Release notes"]);
    }
}
