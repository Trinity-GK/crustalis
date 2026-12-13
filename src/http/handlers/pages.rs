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

/// One of a type's own fields as the site shows it. `value` depends on `kind`: text for `text`,
/// `long_text`, `date` (formatted in the reader's language), `link` and `colour`; sanitized HTML
/// for `markdown`; the option's label for `choice`; a number; `true` for `toggle` (a "no" isn't
/// shown); a list of `ShownFile` for `media` and of `PageCrumb` (live items only) for `reference`.
#[derive(Serialize, Deserialize, TS)]
#[ts(export, rename = "ShownField")]
pub struct ShownField {
    pub key: String,
    pub label: String,
    pub kind: String,
    #[ts(type = "unknown")]
    pub value: serde_json::Value,
}

/// A media-library file in a field, as the site shows it.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct ShownFile {
    name: String,
    url: String,
    alt: String,
    /// `None` for documents, which are linked rather than shown.
    sources: Option<crate::models::ImageSources>,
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
        crate::modules::describe_page(Some(&page), &rendered.ancestors).await?;
    }
    if search.noindex || preview {
        seo::hide_from_search();
    }

    // In the reader's language: a translation's text fields replace the original's.
    let type_fields = shown_fields(&page.page).await?;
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

async fn shown_fields(page: &CmsPage) -> laravel::Result<Vec<ShownField>> {
    let kind = content_types::of(page);
    shown(kind.fields, &kind.values(page)).await
}

/// `values` as the site shows them, field by field in `fields`' order: Markdown as safe HTML,
/// choices by their label, files and items looked up. Fields with nothing to show are left out.
pub async fn shown(
    fields: &'static [content_types::Field],
    values: &std::collections::BTreeMap<String, serde_json::Value>,
) -> laravel::Result<Vec<ShownField>> {
    let mut shown = Vec::new();

    for field in fields {
        let Some(value) = values.get(field.key) else { continue };
        let shown_value = match field.kind {
            FieldKind::Group { fields, .. } => shown_group(fields, value).await?,
            _ => shown_value(field, value).await?,
        };
        if let Some((name, value)) = shown_value {
            shown.push(ShownField {
                key: field.key.to_owned(),
                label: field.label.to_owned(),
                kind: name.to_owned(),
                value,
            });
        }
    }
    Ok(shown)
}

/// A group's entries, each as the list of its fields that have something to show; `None` when no
/// entry has.
async fn shown_group(
    fields: &'static [content_types::Field],
    value: &serde_json::Value,
) -> laravel::Result<Option<(&'static str, serde_json::Value)>> {
    let mut rows = Vec::new();
    for row in value.as_array().into_iter().flatten().filter_map(|row| row.as_object()) {
        let mut shown = Vec::new();
        for field in fields {
            let Some(value) = row.get(field.key) else { continue };
            if let Some((name, value)) = shown_value(field, value).await? {
                shown.push(ShownField {
                    key: field.key.to_owned(),
                    label: field.label.to_owned(),
                    kind: name.to_owned(),
                    value,
                });
            }
        }
        if !shown.is_empty() {
            rows.push(shown);
        }
    }
    Ok((!rows.is_empty())
        .then(|| serde_json::to_value(rows))
        .transpose()?
        .map(|rows| ("group", rows)))
}

/// One value as the site shows it, by its field's kind; `None` when there's nothing to show.
async fn shown_value(
    field: &content_types::Field,
    value: &serde_json::Value,
) -> laravel::Result<Option<(&'static str, serde_json::Value)>> {
    let (name, value) = match field.kind {
        FieldKind::Markdown { .. } => (
            "markdown",
            value.as_str().map(|text| markdown::to_safe_html(text).into()),
        ),
        FieldKind::Choice { options } => (
            "choice",
            options
                .iter()
                .find(|(option, _)| Some(*option) == value.as_str())
                .map(|(_, label)| crate::support::i18n::trans(label).into()),
        ),
        FieldKind::Toggle => (
            "toggle",
            (value == &serde_json::Value::Bool(true)).then_some(value.clone()),
        ),
        FieldKind::Number { .. } => ("number", value.is_i64().then_some(value.clone())),
        FieldKind::Media { .. } => ("media", shown_files(&content_types::ids(value)).await?),
        FieldKind::Reference { .. } => ("reference", shown_items(&content_types::ids(value)).await?),
        FieldKind::Text { .. } => ("text", value.is_string().then_some(value.clone())),
        FieldKind::LongText { .. } => ("long_text", value.is_string().then_some(value.clone())),
        FieldKind::Date => ("date", value.is_string().then_some(value.clone())),
        FieldKind::Link => (
            "link",
            value
                .as_str()
                .filter(|text| content_types::is_link(text))
                .map(Into::into),
        ),
        FieldKind::Colour => (
            "colour",
            value
                .as_str()
                .filter(|text| content_types::is_colour(text))
                .map(Into::into),
        ),
        // Groups don't nest; a group is shown by `shown_group`.
        FieldKind::Group { .. } => ("group", None),
    };
    Ok(value.map(|value| (name, value)))
}

/// The files, in the order the field lists them; `None` when none of them is left.
async fn shown_files(ids: &[u64]) -> laravel::Result<Option<serde_json::Value>> {
    let files = crate::models::Media::in_library()
        .filter(crate::models::Media::id.is_in(ids.to_vec()))
        .get()
        .await?;
    let shown: Vec<ShownFile> = ids
        .iter()
        .filter_map(|id| files.iter().find(|file| file.id == *id))
        .map(|file| ShownFile {
            name: file.original_name.clone(),
            url: file.urls().original,
            alt: file.alt.clone().unwrap_or_default(),
            sources: file.sources(1200),
        })
        .collect();
    Ok((!shown.is_empty()).then(|| serde_json::to_value(shown)).transpose()?)
}

/// The live items, in the order the field lists them, as links; `None` when none is live.
async fn shown_items(ids: &[u64]) -> laravel::Result<Option<serde_json::Value>> {
    let items = CmsPage::live().filter(CmsPage::id.is_in(ids.to_vec())).get().await?;
    let shown: Vec<Crumb> = ids
        .iter()
        .filter_map(|id| items.iter().find(|item| item.id == *id))
        .map(|item| Crumb {
            title: item.title.clone(),
            url: item.url_in("", item.address()),
        })
        .collect();
    Ok((!shown.is_empty()).then(|| serde_json::to_value(shown)).transpose()?)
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
