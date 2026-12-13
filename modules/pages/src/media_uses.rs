//! Where pages and entries use media-library files: their bodies, fields, share images and
//! translations (`Module::media_uses`).

use std::collections::BTreeMap;

use laravel::db;

use cms_kernel::models::{Page, PageTranslation};
use cms_kernel::support::content_types;
use cms_kernel::support::media_usage::MediaUse;

pub async fn all() -> laravel::Result<Vec<MediaUse>> {
    let pages = Page::on_site().get().await?;
    let by_id: BTreeMap<u64, &Page> = pages.iter().map(|page| (page.id, page)).collect();
    let mut uses = Vec::new();

    for page in &pages {
        let url = page.admin_path();
        let mut texts = vec![page.body.clone()];
        let mut ids = Vec::new();
        if let Some(fields) = &page.fields {
            texts.push(fields.clone());
            ids.extend(content_types::of(page).media_ids(page));
        }
        uses.push(MediaUse {
            label: page.title.clone(),
            url: url.clone(),
            texts,
            ids,
        });
        if let Some(id) = page.seo_image_id {
            uses.push(MediaUse {
                label: format!("{} (share image)", page.title),
                url,
                texts: Vec::new(),
                ids: vec![id],
            });
        }
    }

    for translation in PageTranslation::query().get().await? {
        if let Some(page) = by_id.get(&translation.page_id) {
            uses.push(MediaUse {
                label: format!("{} ({})", translation.title, translation.locale),
                url: page.admin_path(),
                texts: vec![translation.body],
                ids: Vec::new(),
            });
        }
    }

    let fields: Vec<(u64, String)> = db::table("page_fields").select(["page_id", "value"]).get().await?;
    for (page_id, value) in fields {
        if let Some(page) = by_id.get(&page_id) {
            uses.push(MediaUse {
                label: page.title.clone(),
                url: page.admin_path(),
                texts: vec![value],
                ids: Vec::new(),
            });
        }
    }

    Ok(uses)
}
