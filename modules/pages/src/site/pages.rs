use laravel::auth::Auth;
use laravel::head::schema::Thing;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

use crate::hooks::Crumb;
use crate::models::{LocalizedPage, Page as CmsPage, PagePolicy, PageRedirect, PageTranslation, Tag, TagLink};
use crate::support::addresses;
use crate::support::content_types::{self, ContentType, FieldKind};
use crate::support::local;
use crate::support::markdown;
use crate::support::opening_hours::Hours;
use crate::support::page_paths;
use crate::support::shown::{ShownField, shown};
use cms_kernel::models::User;
use cms_kernel::support::{content_cache, seo};
use cms_module_media::support::responsive_images;

/// A language the page can be read in, for the language links and `hreflang` tags.
#[derive(Serialize, Deserialize, TS)]
#[ts(export, rename = "PageAlternate")]
pub struct Alternate {
    locale: String,
    url: String,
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
    serve(auth, &content_types::PAGE, &path).await
}

/// An item of `kind` at `path` below the type's prefix. An item of another type found by its slug
/// redirects to its own address.
pub async fn serve(auth: Auth<User>, kind: &ContentType, path: &str) -> laravel::Result<Response> {
    serve_original(auth, kind, path, None).await
}

/// An item in its original language. `prefixed` says whether the address named the default
/// language (`/en/pages/about`); one that doesn't match how addresses name it redirects, either way
/// (`support::addresses`).
pub async fn serve_original(
    auth: Auth<User>,
    kind: &ContentType,
    path: &str,
    segment: Option<&str>,
) -> laravel::Result<Response> {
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

    // Asked for with the language part the default language has: none, or its name or code.
    let named_as_it_should_be = segment == addresses::segment("").as_deref();
    if !named_as_it_should_be || path != page.address() || content_types::of(&page).key != kind.key {
        return Ok(Redirect::to(page.url_in("", page.address()))
            .permanent()
            .into_response());
    }

    Ok(render(page, None).await?.into_response())
}

/// Whether a visitor would find a live item at `path` (`/pages/about`, `/ja/blog/launch`), or an
/// address one used to have, the way the item routes look for them: by the last part of the path,
/// in the language the first part names. For modules that try other forms of an address, such as
/// the routes module's tidying.
pub async fn answers(path: &str) -> laravel::Result<bool> {
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    let (locale, address) = match parts.as_slice() {
        [prefix, address @ ..] if content_types::by_prefix(prefix).is_some() => (String::new(), address),
        [segment, prefix, address @ ..] if content_types::by_prefix(prefix).is_some() => {
            match addresses::locale_of(segment) {
                Some(locale) if locale == cms_kernel::support::i18n::locales().content_default() => {
                    (String::new(), address)
                }
                Some(locale) => (locale, address),
                None => return Ok(false),
            }
        }
        _ => return Ok(false),
    };
    let Some(slug) = address.last().filter(|slug| !slug.is_empty()) else {
        return Ok(false);
    };

    let live = match locale.as_str() {
        "" => CmsPage::live().filter(CmsPage::slug.eq(*slug)).first().await?,
        _ => match PageTranslation::query()
            .filter(
                PageTranslation::site_id.eq(cms_kernel::support::sites::current_id())
                    & PageTranslation::locale.eq(locale.as_str())
                    & PageTranslation::slug.eq(*slug),
            )
            .first()
            .await?
        {
            Some(translation) => {
                CmsPage::live()
                    .filter(CmsPage::id.eq(translation.page_id))
                    .first()
                    .await?
            }
            None => None,
        },
    };

    Ok(match live {
        Some(page) => content_types::is_served(content_types::of(&page)),
        None => PageRedirect::target(&locale, slug).await?.is_some(),
    })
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

    let mut search = crate::support::page_seo::page_seo(&page).await?;
    search.noindex |= preview;
    seo::describe(&search.title, search.description.as_deref()).await?;
    if page.page.is_live() && !preview {
        crate::hooks::describe_page(Some(&page), &rendered.ancestors).await?;
        describe_place(&page).await?;
    }
    if search.noindex || preview {
        seo::hide_from_search();
    }

    // In the reader's language: a translation's text fields replace the original's.
    let type_fields = shown_fields(&page.page).await?;
    // A shared preview link shows the page alone: comments and the like belong to the live page.
    let sections = match preview {
        true => serde_json::Map::new(),
        false => crate::hooks::page_sections(&original).await?,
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
    if kind.own_fields {
        return Ok(Vec::new());
    }
    shown(kind.fields, &kind.values(page)).await
}

/// Structured data for an item with opening hours: a `LocalBusiness` with its hours, and its
/// address, phone and coordinates when its type has them.
async fn describe_place(page: &LocalizedPage) -> laravel::Result<()> {
    let kind = content_types::of(&page.page);
    let values = kind.values(&page.page);
    let first = |of: FieldKind| {
        kind.fields
            .iter()
            .filter(|field| field.kind == of)
            .find_map(|field| values.get(field.key))
    };
    let Some(hours) = first(FieldKind::Hours).and_then(|hours| Hours::parse(hours).ok()) else {
        return Ok(());
    };
    let local = local::local().await?;
    let today = laravel::now().timestamp().to_zoned_datetime(local.zone.clone()).date();
    let mut thing = Thing::new("LocalBusiness")
        .set("name", &page.page.title)
        .set("url", format!("{}{}", seo::site_base(), page.url))
        .set("openingHoursSpecification", hours.schema(today));
    if let Some(phone) = first(FieldKind::Phone).and_then(Value::as_str) {
        thing = thing.set("telephone", phone);
    }
    let address = first(FieldKind::Address);
    if let Some(address) = address {
        let country = address["country"].as_str().or(local.country_code());
        let mut postal = serde_json::Map::from_iter([("@type".to_owned(), json!("PostalAddress"))]);
        let parts = [
            ("streetAddress", address["street"].as_str()),
            ("addressLocality", address["city"].as_str()),
            ("addressRegion", address["region"].as_str()),
            ("postalCode", address["postal_code"].as_str()),
            ("addressCountry", country),
        ];
        for (name, part) in parts {
            if let Some(part) = part {
                postal.insert(name.to_owned(), json!(part.replace('\n', ", ")));
            }
        }
        thing = thing.set("address", Value::Object(postal));
    }
    let place = address
        .filter(|address| address["lat"].is_number())
        .or_else(|| first(FieldKind::Location));
    if let Some(place) = place {
        thing = thing.set(
            "geo",
            json!({ "@type": "GeoCoordinates", "latitude": place["lat"], "longitude": place["lng"] }),
        );
    }
    head::merge(Head::new().schema(thing));
    Ok(())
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
        fields: crate::hooks::fields::json(original.id).await?,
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
