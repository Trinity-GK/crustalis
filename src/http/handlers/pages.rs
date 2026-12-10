use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::models::{LocalizedPage, Page as CmsPage, PagePolicy, PageRedirect, PageTranslation, Tag, TagLink, User};
use crate::support::content_types::{self, ContentType, FieldKind};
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

/// One of a type's own fields as the site shows it.
#[derive(Serialize, Deserialize, TS)]
#[ts(export, rename = "ShownField")]
pub struct ShownField {
    key: String,
    label: String,
    /// `text` or `date`; dates are formatted in the reader's language.
    kind: String,
    value: String,
}

/// `/pages/{path}`. Slugs are unique, so the last segment finds the page; any other path to it
/// (from before a parent changed, say) redirects to the current one.
pub async fn show(auth: Auth<User>, Params(path): Params<String>) -> laravel::Result<Response> {
    serve(auth, &content_types::PAGE, &path).await
}

/// An item of `kind` at `path` below the type's prefix. An item of another type found by its slug
/// redirects to its own address.
pub async fn serve(auth: Auth<User>, kind: &ContentType, path: &str) -> laravel::Result<Response> {
    let slug = last_segment(path);
    let Some(page) = CmsPage::on_site().filter(CmsPage::slug.eq(slug)).first().await? else {
        return moved("", slug).await;
    };

    // A draft may sit at an address a live page used to have: visitors still follow the redirect.
    if !auth.can(PagePolicy::view, &page).await? {
        return moved("", slug).await;
    }
    if !content_types::is_served(content_types::of(&page)) {
        laravel::abort!(404);
    }

    if path != page.address() || content_types::of(&page).key != kind.key {
        return Ok(Redirect::to(page.url_in("", page.address()))
            .permanent()
            .into_response());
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
    show_page(original, translation, false).await
}

/// The page as it is now, draft or not, for someone holding a preview link: never cached, never
/// indexed, and marked as a preview.
pub async fn render_preview(original: CmsPage) -> laravel::Result<Page> {
    show_page(original, None, true).await
}

async fn show_page(original: CmsPage, translation: Option<&PageTranslation>, preview: bool) -> laravel::Result<Page> {
    let page = match translation {
        Some(translation) => LocalizedPage::translated(original.clone(), translation),
        None => LocalizedPage::original(original.clone()),
    };

    // Live pages are the same for every reader, so they're cached; drafts (seen only by staff
    // previewing them) are always rendered fresh...
    let rendered = match page.page.is_live() && !preview {
        true => {
            let key = format!("page:{}:{}", page.page.id, page.locale);
            content_cache::remember(&key, async || build(&original, &page).await).await?
        }
        false => build(&original, &page).await?,
    };

    let mut search = seo::page_seo(&page).await?;
    search.noindex |= preview;
    seo::describe(&search.title, search.description.as_deref()).await?;
    if page.page.is_live() && !preview {
        seo::describe_article(&page, &rendered.ancestors).await?;
    }
    if search.noindex || preview {
        seo::hide_from_search();
    }

    let type_fields = shown_fields(&original);
    // A shared preview link shows the page alone: comments and the like belong to the live page.
    let sections = match preview {
        true => serde_json::Map::new(),
        false => crate::modules::page_sections(&original).await?,
    };

    Ok(inertia::render(
        "pages/Show",
        props! {
            page,
            "typeFields" => type_fields,
            "alternates" => rendered.alternates,
            "ancestors" => rendered.ancestors,
            "tags" => rendered.tags,
            "bodyHtml" => rendered.body_html,
            "fields" => rendered.fields,
            sections,
            "seo" => search,
            preview,
        },
    ))
}

fn shown_fields(page: &CmsPage) -> Vec<ShownField> {
    let kind = content_types::of(page);
    let values = kind.values(page);

    kind.fields
        .iter()
        .filter_map(|field| {
            values.get(field.key).map(|value| ShownField {
                key: field.key.to_owned(),
                label: field.label.to_owned(),
                kind: match field.kind {
                    FieldKind::Text { .. } => "text",
                    FieldKind::Date => "date",
                }
                .to_owned(),
                value: value.clone(),
            })
        })
        .collect()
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
        let Some(parent) = CmsPage::on_site().find(id).await? else {
            break;
        };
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
