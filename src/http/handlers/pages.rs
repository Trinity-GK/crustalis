use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::models::{
    LocalizedPage, Page as CmsPage, PagePolicy, PageRedirect, PageTranslation, Tag, TagLink, User, page_path,
};
use crate::support::{content_cache, markdown, page_paths, responsive_images, seo};

/// A language the page can be read in, for the language links and `hreflang` tags.
#[derive(Serialize, Deserialize, TS)]
#[ts(export, rename = "PageAlternate")]
pub struct Alternate {
    locale: String,
    url: String,
}

/// A live page above this one, for the breadcrumb trail.
#[derive(Clone, Serialize, Deserialize, TS)]
#[ts(export, rename = "PageCrumb")]
pub struct Crumb {
    pub title: String,
    pub url: String,
}

/// What it costs to show a page: its Markdown rendered and sanitized, its other languages, and the
/// pages above it.
#[derive(Serialize, Deserialize)]
struct Rendered {
    body_html: String,
    alternates: Vec<Alternate>,
    #[serde(default)]
    ancestors: Vec<Crumb>,
    #[serde(default)]
    tags: Vec<TagLink>,
    /// Module page fields, `{ module: { key: value } }`.
    #[serde(default)]
    fields: serde_json::Map<String, serde_json::Value>,
}

/// `/pages/{path}`. Slugs are unique, so the last segment finds the page; any other path to it
/// (from before a parent changed, say) redirects to the current one.
pub async fn show(auth: Auth<User>, Params(path): Params<String>) -> laravel::Result<Response> {
    let slug = last_segment(&path);
    let Some(page) = CmsPage::first_where(CmsPage::slug.eq(slug)).await? else {
        return moved("", slug).await;
    };

    // A draft may sit at an address a live page used to have: visitors still follow the redirect.
    if !auth.can(PagePolicy::view, &page).await? {
        return moved("", slug).await;
    }

    if path != page.address() {
        return Ok(Redirect::to(page_path("", page.address())).permanent().into_response());
    }

    Ok(render(page, None).await?.into_response())
}

pub fn last_segment(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or_default()
}

/// An address a page used to have: a permanent redirect to where it lives now, so old links and
/// search results keep working. Otherwise a 404.
pub async fn moved(locale: &str, slug: &str) -> laravel::Result<Response> {
    match PageRedirect::target(locale, slug).await? {
        Some(path) => Ok(Redirect::to(path).permanent().into_response()),
        None => laravel::abort!(404),
    }
}

/// Renders `page` in its original language, or in the language of `translation`.
pub async fn render(original: CmsPage, translation: Option<&PageTranslation>) -> laravel::Result<Page> {
    let page = match translation {
        Some(translation) => LocalizedPage::translated(original.clone(), translation),
        None => LocalizedPage::original(original.clone()),
    };

    // Live pages are the same for every reader, so they're cached; drafts (seen only by staff
    // previewing them) are always rendered fresh...
    let rendered = match page.page.is_live() {
        true => {
            let key = format!("page:{}:{}", page.page.id, page.locale);
            content_cache::remember(&key, async || build(&original, &page).await).await?
        }
        false => build(&original, &page).await?,
    };

    seo::describe(&page.page.title, page.page.excerpt.as_deref()).await?;
    match page.page.is_live() {
        true => seo::describe_article(&page, &rendered.ancestors).await?,
        false => seo::hide_from_search(),
    }

    Ok(inertia::render(
        "pages/Show",
        props! {
            page,
            "alternates" => rendered.alternates,
            "ancestors" => rendered.ancestors,
            "tags" => rendered.tags,
            "bodyHtml" => rendered.body_html,
            "fields" => rendered.fields,
            "ogImage" => format!(
                "/og/pages/{}/card.png?locale={}&v={}",
                page.page.id,
                page.locale,
                page.page.updated_at.as_second()
            ),
        },
    ))
}

/// `original` is the page as stored, in its own language; `page` is what this reader gets.
async fn build(original: &CmsPage, page: &LocalizedPage) -> laravel::Result<Rendered> {
    let translations = PageTranslation::of(original).await?;

    let alternates = std::iter::once(LocalizedPage::original(original.clone()))
        .chain(
            translations
                .iter()
                .map(|translation| LocalizedPage::translated(original.clone(), translation)),
        )
        .map(|version| Alternate {
            locale: version.locale,
            url: version.url,
        })
        .collect();

    Ok(Rendered {
        body_html: responsive_images::enhance(&markdown::to_safe_html(&page.page.body)).await?,
        alternates,
        ancestors: ancestors(original, &page.locale).await?,
        tags: original.tags().get().await?.iter().map(Tag::link).collect(),
        fields: crate::modules::page_fields::json(original.id).await?,
    })
}

/// The live pages above `page`, from the top, in `locale` where they're translated. A parent that
/// isn't live is left out of the trail, never shown.
async fn ancestors(page: &CmsPage, locale: &str) -> laravel::Result<Vec<Crumb>> {
    let mut trail = Vec::new();
    let mut next = page.parent_id;

    while let Some(id) = next
        && trail.len() < page_paths::MAX_DEPTH
    {
        let Some(parent) = CmsPage::find(id).await? else { break };
        next = parent.parent_id;

        if parent.is_live() {
            let translation = PageTranslation::of(&parent)
                .await?
                .into_iter()
                .find(|t| t.locale == locale);
            let parent = match &translation {
                Some(translation) => LocalizedPage::translated(parent, translation),
                None => LocalizedPage::original(parent),
            };
            trail.push(Crumb {
                title: parent.page.title,
                url: parent.url,
            });
        }
    }

    trail.reverse();
    Ok(trail)
}
