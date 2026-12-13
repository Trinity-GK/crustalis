//! Printable pages: live pages of the types chosen in Settings → PDF get a "PDF" link under them,
//! to the page as a PDF made from the "Printable page" template. A PDF is kept on the media disk
//! (so S3 works) under a name made from everything in it, so saving the page, its template or the
//! site's look makes the next request build a new one, and the old one is deleted then.

use laravel::prelude::*;
use laravel::stream::TryStreamExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::templates::{self, Starter};
use cms_kernel::config::cms::Cms;
use cms_kernel::modules::settings;
use cms_kernel::support::i18n;
use cms_module_pages::models::{LocalizedPage, Page, PageStatus, PageTranslation};
use cms_module_pages::support::content_types;
use cms_module_pages::support::shown::shown;

pub const PAGE: Starter = Starter {
    key: "page",
    name: "Printable page",
    description: "The PDF of a page, linked under pages of the types chosen in Settings → PDF.",
    source: include_str!("../resources/typst/page.typ"),
    sample,
    sample_markdown: SAMPLE_MARKDOWN,
};

fn sample() -> Value {
    json!({
        "title": "Lunch menu",
        "excerpt": "Served from noon until three, every day but Monday.",
        "fields": [
            { "label": "Opening hours", "value": "Tuesday to Sunday, 12:00–15:00" },
            { "label": "Phone", "value": "+31 20 123 4567" },
        ],
        "url": format!("{}/pages/lunch-menu", cms_kernel::support::seo::site_base()),
        "updated": "2026-12-14",
    })
}

const SAMPLE_MARKDOWN: &str = "## Starters\n\n\
| Dish | Notes | Price |\n|:--|:--|--:|\n| Soup of the day | Ask us | €6.50 |\n| Bruschetta | *Tomato, basil* | €7.00 |\n\n\
## Mains\n\n- Risotto with mushrooms\n- Fish of the day, **grilled**\n\n\
> Everything is made in our kitchen the same morning.\n";

/// The content types whose pages get a PDF, from Settings → PDF.
pub async fn offered(kind: &str) -> laravel::Result<bool> {
    let chosen = settings::of("pdf".to_owned()).await?;
    Ok(chosen.text("types").split(',').map(str::trim).any(|key| key == kind))
}

/// The link under a page, for `resources/js/site/PageSection.vue`.
pub async fn section(page: &Page) -> laravel::Result<Option<Value>> {
    let live = page.status == PageStatus::Published && page.deleted_at.is_none();
    if !live || !offered(&page.content_type).await? {
        return Ok(None);
    }
    let locale = i18n::current();
    let url = match locale == i18n::locales().content_default() {
        true => format!("/pdf/pages/{}", page.id),
        false => format!("/pdf/pages/{}?locale={locale}", page.id),
    };
    Ok(Some(json!({ "url": url })))
}

#[laravel::query]
pub struct Language {
    locale: Option<String>,
}

/// `/pdf/pages/{page}`: a live page as a PDF, in the language asked for when it has that translation.
pub async fn show(Params(id): Params<u64>, Query(language): Query<Language>) -> laravel::Result<Response> {
    let Some(page) = Page::live().filter(Page::id.eq(id)).first().await? else {
        laravel::abort!(404);
    };
    if !offered(&page.content_type).await? || !content_types::is_served(content_types::of(&page)) {
        laravel::abort!(404);
    }
    let locale = language
        .locale
        .filter(|locale| i18n::locales().is_supported(locale))
        .unwrap_or_else(|| i18n::locales().content_default());
    let translations = PageTranslation::of(&page).await?;
    let page = LocalizedPage::best(page, &translations, &locale);
    let file = format!("{}.pdf", page.page.slug);

    Ok(pdf(&page)
        .await?
        .into_response()
        .with_header("content-type", "application/pdf")
        .with_header("content-disposition", format!("inline; filename=\"{file}\""))
        .with_header("cache-control", "public, max-age=300"))
}

/// The page's PDF: the kept one when nothing in it changed, else a new one.
async fn pdf(page: &LocalizedPage) -> laravel::Result<Vec<u8>> {
    let (source, _) = templates::current(&PAGE).await?;
    let data = data(page).await?;
    let look = format!(
        "{:?}{:?}",
        settings::of("pdf".to_owned()).await?.text("accent"),
        settings::of("fonts".to_owned()).await?.text("body"),
    );
    let name = fingerprint(&[&source, &data.to_string(), &page.page.body, &look, &page.locale]);
    let directory = format!("pdf/pages/{}", page.page.id);
    let path = format!("{directory}/{}-{name}.pdf", page.locale);

    let disk = laravel::storage::disk(&laravel::config().section::<Cms>().media_disk)?;
    if let Ok(bytes) = disk.get(&path).await {
        return Ok(bytes.to_vec());
    }

    let pdf = templates::typeset(source, &data, Some(&page.page.body))
        .await?
        .map_err(|problem| laravel::Error::msg(format!("The printable page template: {problem}")))?;

    let old: Vec<String> = disk.files(&directory).try_collect().await.unwrap_or_default();
    for file in old.iter().filter(|file| {
        file.rsplit('/')
            .next()
            .is_some_and(|name| name.starts_with(&format!("{}-", page.locale)))
    }) {
        disk.delete(file).await?;
    }
    disk.put(&path, pdf.clone()).await?;

    Ok(pdf)
}

fn fingerprint(parts: &[&str]) -> String {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update(part.as_bytes());
        hash.update([0]);
    }
    hex::encode(&hash.finalize()[..8])
}

/// What the template reads from `data.json`.
async fn data(page: &LocalizedPage) -> laravel::Result<Value> {
    let kind = content_types::of(&page.page);
    let fields: Vec<Value> = shown(kind.fields, &kind.values(&page.page))
        .await?
        .into_iter()
        .filter_map(|field| plain(&field.value).map(|value| json!({ "label": field.label, "value": value })))
        .collect();
    let base = cms_kernel::support::seo::site_base();

    Ok(json!({
        "title": page.page.title,
        "excerpt": page.page.excerpt.as_deref().filter(|excerpt| !excerpt.trim().is_empty()),
        "fields": fields,
        "url": format!("{}{}", base.trim_end_matches('/'), page.url),
        "updated": page.page.updated_at.strftime("%Y-%m-%d").to_string(),
        "locale": page.locale,
    }))
}

/// A field's value as one line of text, as the site shows it; `None` for what paper can't show.
fn plain(value: &Value) -> Option<String> {
    let text = match value {
        Value::String(text) => without_tags(text),
        Value::Number(number) => number.to_string(),
        Value::Bool(true) => i18n::trans("Yes"),
        Value::Bool(false) => i18n::trans("No"),
        Value::Array(items) => items.iter().filter_map(plain).collect::<Vec<_>>().join(", "),
        Value::Object(object) => ["formatted", "label", "text", "name", "title", "url"]
            .iter()
            .find_map(|key| object.get(*key).and_then(plain))?,
        Value::Null => return None,
    };
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!text.is_empty()).then_some(text)
}

/// The text of HTML the site rendered (a Markdown field), for one line on paper.
fn without_tags(html: &str) -> String {
    let mut text = String::with_capacity(html.len());
    let mut in_tag = false;
    for character in html.chars() {
        match character {
            '<' => {
                in_tag = true;
                text.push(' ');
            }
            '>' if in_tag => in_tag = false,
            character if !in_tag => text.push(character),
            _ => {}
        }
    }
    text.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_print_as_one_line_of_text() {
        assert_eq!(
            plain(&json!("<p>Fresh <em>daily</em> &amp; local</p>")).as_deref(),
            Some("Fresh daily & local")
        );
        assert_eq!(
            plain(&json!(["Vegan", "Gluten-free"])).as_deref(),
            Some("Vegan, Gluten-free")
        );
        assert_eq!(
            plain(&json!({ "formatted": "€6.50", "amount": 650 })).as_deref(),
            Some("€6.50")
        );
        assert_eq!(plain(&json!(null)), None);
        assert_eq!(plain(&json!("  ")), None);
    }
}
