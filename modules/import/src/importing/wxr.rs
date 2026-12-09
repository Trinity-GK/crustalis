//! WordPress's export format (WXR): an RSS file with `wp:` elements. Read with a streaming parser
//! that never loads a DTD, and a file with any `<!DOCTYPE>` is refused outright, so external
//! entities (XXE) and entity expansion ("billion laughs") can't happen.

use std::collections::HashMap;

use laravel::time::Timestamp;
use quick_xml::XmlVersion;
use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;

use super::{Body, ImportError, Item, ItemKind, Plan};
use cms_kernel::models::PageStatus;

/// The largest export accepted.
pub const MAX_BYTES: usize = 50 * 1024 * 1024;

#[derive(Default)]
struct Raw {
    id: String,
    title: String,
    link: String,
    creator: String,
    content: String,
    excerpt: String,
    date_gmt: String,
    slug: String,
    status: String,
    parent: String,
    post_type: String,
    attachment_url: String,
    thumbnail_id: String,
    meta_key: String,
    categories: Vec<String>,
}

pub fn parse(bytes: &[u8]) -> Result<Plan, ImportError> {
    if bytes.len() > MAX_BYTES {
        return Err(ImportError::TooLarge);
    }

    let mut reader = Reader::from_reader(bytes);
    let mut buffer = Vec::new();
    let mut path: Vec<String> = Vec::new();
    let mut text = String::new();
    let mut site = String::new();
    let mut authors: HashMap<String, String> = HashMap::new();
    let mut author = (String::new(), String::new());
    let mut raw = Raw::default();
    let mut category_is_tag = false;
    let mut items: Vec<Raw> = Vec::new();

    loop {
        let event = reader
            .read_event_into(&mut buffer)
            .map_err(|error| ImportError::Invalid(error.to_string()))?;
        match event {
            Event::DocType(_) => return Err(ImportError::Invalid("document type declarations aren't allowed".into())),
            Event::Start(element) => {
                let name = name_of(&element);
                match name.as_str() {
                    "item" => raw = Raw::default(),
                    "wp:author" => author = Default::default(),
                    "category" => {
                        category_is_tag = attribute(&element, "domain")
                            .is_some_and(|domain| domain == "post_tag" || domain == "category")
                    }
                    _ => {}
                }
                path.push(name);
                text.clear();
            }
            Event::Text(content) => text.push_str(
                &content
                    .decode()
                    .map_err(|error| ImportError::Invalid(error.to_string()))?,
            ),
            Event::CData(content) => text.push_str(&String::from_utf8_lossy(&content)),
            Event::GeneralRef(reference) => {
                if let Ok(Some(character)) = reference.resolve_char_ref() {
                    text.push(character);
                } else {
                    let name = reference
                        .decode()
                        .map_err(|error| ImportError::Invalid(error.to_string()))?;
                    match name.as_ref() {
                        "amp" => text.push('&'),
                        "lt" => text.push('<'),
                        "gt" => text.push('>'),
                        "quot" => text.push('"'),
                        "apos" => text.push('\''),
                        other => return Err(ImportError::Invalid(format!("unknown entity &{other};"))),
                    }
                }
            }
            Event::End(_) => {
                let name = path.pop().unwrap_or_default();
                let value = std::mem::take(&mut text);
                let in_item = path.iter().any(|segment| segment == "item");
                match (name.as_str(), in_item) {
                    ("wp:base_site_url", false) => site = value.trim().trim_end_matches('/').to_owned(),
                    ("wp:author_login", false) => author.0 = value.trim().to_owned(),
                    ("wp:author_email", false) => author.1 = value.trim().to_lowercase(),
                    ("wp:author", false) => {
                        authors.insert(std::mem::take(&mut author.0), std::mem::take(&mut author.1));
                    }
                    ("item", _) => items.push(std::mem::take(&mut raw)),
                    ("title", true) => raw.title = value.trim().to_owned(),
                    ("link", true) => raw.link = value.trim().to_owned(),
                    ("dc:creator", true) => raw.creator = value.trim().to_owned(),
                    ("content:encoded", true) => raw.content = value,
                    ("excerpt:encoded", true) => raw.excerpt = value.trim().to_owned(),
                    ("wp:post_id", true) => raw.id = value.trim().to_owned(),
                    ("wp:post_date_gmt", true) => raw.date_gmt = value.trim().to_owned(),
                    ("wp:post_name", true) => raw.slug = value.trim().to_owned(),
                    ("wp:status", true) => raw.status = value.trim().to_owned(),
                    ("wp:post_parent", true) => raw.parent = value.trim().to_owned(),
                    ("wp:post_type", true) => raw.post_type = value.trim().to_owned(),
                    ("wp:attachment_url", true) => raw.attachment_url = value.trim().to_owned(),
                    ("wp:meta_key", true) => raw.meta_key = value.trim().to_owned(),
                    ("wp:meta_value", true) if raw.meta_key == "_thumbnail_id" => {
                        raw.thumbnail_id = value.trim().to_owned()
                    }
                    ("category", true) if category_is_tag && !value.trim().is_empty() => {
                        raw.categories.push(value.trim().to_owned());
                    }
                    _ => {}
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buffer.clear();
    }

    if site.is_empty() && items.is_empty() {
        return Err(ImportError::Invalid("this isn't a WordPress export".into()));
    }

    let attachments: HashMap<&str, &str> = items
        .iter()
        .filter(|raw| raw.post_type == "attachment" && !raw.attachment_url.is_empty())
        .map(|raw| (raw.id.as_str(), raw.attachment_url.as_str()))
        .collect();

    let mut plan = Plan {
        source: format!("wordpress:{site}"),
        items: Vec::new(),
    };
    for raw in &items {
        let kind = match raw.post_type.as_str() {
            "page" => ItemKind::Page,
            "post" => ItemKind::Post,
            _ => continue,
        };
        if matches!(raw.status.as_str(), "trash" | "auto-draft" | "inherit") || raw.id.is_empty() {
            continue;
        }

        let published_at = wordpress_date(&raw.date_gmt);
        let status = match raw.status.as_str() {
            "publish" | "future" => PageStatus::Published,
            _ => PageStatus::Draft,
        };

        let mut old_paths = vec![format!("/?p={}", raw.id)];
        if kind == ItemKind::Page {
            old_paths.push(format!("/?page_id={}", raw.id));
        }
        if let Some(path) = path_of(&raw.link, &site).filter(|path| !old_paths.contains(path)) {
            old_paths.push(path);
        }

        let mut tags = raw.categories.clone();
        tags.retain(|tag| !tag.eq_ignore_ascii_case("uncategorized"));

        plan.items.push(Item {
            kind,
            external_id: raw.id.clone(),
            parent_external_id: Some(raw.parent.clone()).filter(|parent| !parent.is_empty() && parent != "0"),
            title: raw.title.clone(),
            slug: raw.slug.clone(),
            excerpt: Some(super::plain_text(&raw.excerpt)).filter(|excerpt| !excerpt.is_empty()),
            description: None,
            body: Body::Html(raw.content.clone()),
            status,
            published_at,
            tags,
            author_email: authors.get(&raw.creator).cloned().filter(|email| !email.is_empty()),
            featured_image: attachments.get(raw.thumbnail_id.as_str()).map(|url| (*url).to_owned()),
            old_paths,
        });
    }

    Ok(plan)
}

fn name_of(element: &BytesStart<'_>) -> String {
    String::from_utf8_lossy(element.name().as_ref()).into_owned()
}

fn attribute(element: &BytesStart<'_>, name: &str) -> Option<String> {
    element.try_get_attribute(name).ok().flatten().and_then(|attribute| {
        attribute
            .normalized_value(XmlVersion::Implicit1_0)
            .ok()
            .map(|value| value.into_owned())
    })
}

/// `2020-01-31 09:15:00` in UTC; WordPress writes `0000-00-00 00:00:00` for drafts.
fn wordpress_date(value: &str) -> Option<Timestamp> {
    if value.is_empty() || value.starts_with("0000") {
        return None;
    }
    format!("{}Z", value.replacen(' ', "T", 1)).parse().ok()
}

/// The path (and query) of a permalink on the old site, such as `/2020/01/hello-world/`.
fn path_of(link: &str, site: &str) -> Option<String> {
    let link = url::Url::parse(link).ok()?;
    if !site.is_empty() {
        let site = url::Url::parse(site).ok()?;
        if link.host_str() != site.host_str() {
            return None;
        }
    }
    let path = match link.query() {
        Some(query) => format!("{}?{query}", link.path()),
        None => link.path().to_owned(),
    };
    (path != "/").then_some(path)
}
