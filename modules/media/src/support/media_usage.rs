//! Where media-library files are used: the site's settings, and the places modules report
//! (`MediaHooks::media_uses`), such as the pages module's page bodies, fields and share images. A file
//! is found by its storage directory (`media/{ulid}/…`, unique per upload) or its `/img/{id}/…`
//! address.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use ts_rs::TS;

use crate::models::Media;
use cms_kernel::support::settings;

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, rename = "MediaUsage")]
pub struct Usage {
    pub label: String,
    /// Where to edit the thing that uses it.
    pub url: String,
}

/// Something a module reports as using files: text to search for file addresses (Markdown, field
/// values) and ids it names outright, such as a share image.
pub struct MediaUse {
    pub label: String,
    /// Where to edit it.
    pub url: String,
    pub texts: Vec<String>,
    pub ids: Vec<u64>,
}

/// Every use of every file, keyed by media id.
pub async fn all() -> laravel::Result<BTreeMap<u64, Vec<Usage>>> {
    let media: Vec<(u64, String)> = Media::in_library()
        .get()
        .await?
        .into_iter()
        .map(|media| (media.id, media.directory))
        .collect();
    let by_directory: BTreeMap<&str, u64> = media.iter().map(|(id, dir)| (dir.as_str(), *id)).collect();
    let known: BTreeSet<u64> = media.iter().map(|(id, _)| *id).collect();

    let mut usages: BTreeMap<u64, Vec<Usage>> = BTreeMap::new();
    let mut add = |ids: BTreeSet<u64>, label: &str, url: &str| {
        for id in ids.into_iter().filter(|id| known.contains(id)) {
            let usage = Usage {
                label: label.to_owned(),
                url: url.to_owned(),
            };
            let list = usages.entry(id).or_default();
            if !list.contains(&usage) {
                list.push(usage);
            }
        }
    };

    for (_, hooks) in crate::hooks::of(&cms_kernel::modules::enabled(&laravel::config())) {
        for place in hooks.media_uses().await? {
            let mut ids: BTreeSet<u64> = place.ids.into_iter().collect();
            for text in &place.texts {
                ids.extend(referenced(text, &by_directory));
            }
            add(ids, &place.label, &place.url);
        }
    }

    let rows: Vec<(String, String)> = settings::on_site().select(["key", "value"]).get().await?;
    for (key, value) in rows {
        add(
            referenced(&value, &by_directory),
            &format!("Setting: {key}"),
            "/admin/settings",
        );
    }

    Ok(usages)
}

/// Ids of the files a piece of text points at.
fn referenced(text: &str, by_directory: &BTreeMap<&str, u64>) -> BTreeSet<u64> {
    let mut ids = BTreeSet::new();

    for (at, _) in text.match_indices("media/") {
        let rest = &text[at + "media/".len()..];
        let directory: String = rest.chars().take_while(char::is_ascii_alphanumeric).collect();
        if let Some(&id) = by_directory.get(directory.as_str()) {
            ids.insert(id);
        }
    }

    // `/img/{directory}/…`, or `/img/{id}/…` for images from before 2.3.2.
    for (at, _) in text.match_indices("/img/") {
        let key: String = text[at + "/img/".len()..]
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect();
        if let Some(&id) = by_directory.get(key.as_str()) {
            ids.insert(id);
        } else if key.bytes().all(|byte| byte.is_ascii_digit())
            && let Ok(id) = key.parse()
        {
            ids.insert(id);
        }
    }

    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_usage_1_finds_files_by_directory_and_img_address() {
        let directories = BTreeMap::from([("01abc", 4), ("01xyz", 9)]);
        let text = "![a](/storage/media/01abc/large.jpg) and <img src=\"/img/12/w640.avif\"> <img src=\"/img/01xyz/w320.webp\"> /storage/media/01nope/x.png";

        assert_eq!(referenced(text, &directories), BTreeSet::from([4, 9, 12]));
        assert!(referenced("nothing here", &directories).is_empty());
    }
}
