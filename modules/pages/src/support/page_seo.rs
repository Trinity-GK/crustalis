//! What search engines and link previews get for a page: the kernel's head helpers
//! (`cms_kernel::support::seo`) with the page's own SEO fields.

use cms_module_media::models::Media;

use crate::models::LocalizedPage;

/// What search engines and link previews get for a page: its own overrides where set, else the
/// title, the excerpt and the share card a module draws (the og_images module).
#[derive(Clone, Debug, PartialEq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PageSeo {
    pub title: String,
    pub description: Option<String>,
    /// A path or URL to the share image; `None` when the page has none and no module draws one.
    pub image: Option<String>,
    pub noindex: bool,
}

pub async fn page_seo(page: &LocalizedPage) -> laravel::Result<PageSeo> {
    let own = |value: &Option<String>| {
        value
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
    };

    let image = match page.page.seo_image_id {
        Some(id) => Media::find(id)
            .await?
            .filter(Media::is_image)
            .map(|media| media.urls().large),
        None => None,
    };

    Ok(PageSeo {
        title: own(&page.page.seo_title).unwrap_or_else(|| page.page.title.clone()),
        description: own(&page.page.seo_description).or_else(|| own(&page.page.excerpt)),
        image: image.or_else(|| crate::hooks::share_image(page)),
        noindex: page.page.noindex || !page.page.is_live(),
    })
}

/// A share image must be an image in the media library.
pub async fn check_share_image(id: Option<u64>) -> laravel::Result<()> {
    if let Some(id) = id
        && !Media::in_library()
            .find(id)
            .await?
            .is_some_and(|media| media.is_image())
    {
        laravel::validation::invalid!(seo_image_id => "Choose an image from the media library.");
    }

    Ok(())
}

/// The chosen share image's thumbnail, for the admin form.
pub async fn share_image_thumb(id: Option<u64>) -> laravel::Result<Option<String>> {
    Ok(match id {
        Some(id) => Media::find(id).await?.map(|media| media.urls().thumb),
        None => None,
    })
}
