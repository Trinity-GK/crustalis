//! Where media-library files are used: page and entry bodies (Markdown and blocks), their
//! translations, module fields, share images and settings. A file is found by its storage
//! directory (`media/{ulid}/…`, unique per upload) or its `/img/{id}/…` address.

use std::collections::{BTreeMap, BTreeSet};

use laravel::db;
use serde::Serialize;
use ts_rs::TS;

use crate::models::{Media, Page, PageTranslation};
use crate::support::{content_types, settings};

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, rename = "MediaUsage")]
pub struct Usage {
    pub label: String,
    /// Where to edit the thing that uses it.
    pub url: String,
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

    let pages = Page::on_site().get().await?;
    let edit_url = |page: &Page| match page.content_type.as_str() {
        key if key == content_types::PAGE.key => format!("/admin/pages/{}/edit", page.id),
        key => format!("/admin/content/{key}/{}/edit", page.id),
    };
    let page_by_id: BTreeMap<u64, &Page> = pages.iter().map(|page| (page.id, page)).collect();

    for page in &pages {
        add(referenced(&page.body, &by_directory), &page.title, &edit_url(page));
        if let Some(fields) = &page.fields {
            add(referenced(fields, &by_directory), &page.title, &edit_url(page));
            add(
                content_types::of(page).media_ids(page).into_iter().collect(),
                &page.title,
                &edit_url(page),
            );
        }
        if let Some(id) = page.seo_image_id {
            add(
                BTreeSet::from([id]),
                &format!("{} (share image)", page.title),
                &edit_url(page),
            );
        }
    }

    for translation in PageTranslation::query().get().await? {
        if let Some(page) = page_by_id.get(&translation.page_id) {
            let label = format!("{} ({})", translation.title, translation.locale);
            add(referenced(&translation.body, &by_directory), &label, &edit_url(page));
        }
    }

    let fields: Vec<(u64, String)> = db::table("page_fields").select(["page_id", "value"]).get().await?;
    for (page_id, value) in fields {
        if let Some(page) = page_by_id.get(&page_id) {
            add(referenced(&value, &by_directory), &page.title, &edit_url(page));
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

    for (at, _) in text.match_indices("/img/") {
        let digits: String = text[at + "/img/".len()..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        if let Ok(id) = digits.parse() {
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
        let text =
            "![a](/storage/media/01abc/large.jpg) and <img src=\"/img/12/w640.avif\"> /storage/media/01nope/x.png";

        assert_eq!(referenced(text, &directories), BTreeSet::from([4, 12]));
        assert!(referenced("nothing here", &directories).is_empty());
    }
}
