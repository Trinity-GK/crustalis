//! Markdown files with front matter, from a folder (on the server, through the console) or a zip
//! (uploaded). A zip is read entry by entry with every size checked as it's read, never trusting
//! the sizes the archive claims, so a zip bomb stops at the limits below.

use std::io::Read;
use std::path::Path;

use laravel::time::Timestamp;

use super::{Body, ImportError, Item, ItemKind, Plan};
use cms_module_pages::models::PageStatus;

/// The largest zip accepted.
pub const MAX_ZIP_BYTES: usize = 50 * 1024 * 1024;
/// The most a single Markdown file may hold.
pub const MAX_FILE_BYTES: u64 = 1024 * 1024;
/// The most all files together may hold once unpacked.
pub const MAX_TOTAL_BYTES: u64 = 100 * 1024 * 1024;
/// The most files read from one zip or folder.
pub const MAX_FILES: usize = 5_000;

pub fn from_zip(bytes: &[u8]) -> Result<Plan, ImportError> {
    if bytes.len() > MAX_ZIP_BYTES {
        return Err(ImportError::TooLarge);
    }
    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|error| ImportError::Invalid(error.to_string()))?;
    if archive.len() > MAX_FILES * 2 {
        return Err(ImportError::TooLarge);
    }

    let mut files = Vec::new();
    let mut total = 0u64;
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|error| ImportError::Invalid(error.to_string()))?;
        let Some(name) = entry.enclosed_name() else {
            continue;
        };
        if !entry.is_file() || !is_markdown(&name) || is_hidden(&name) {
            continue;
        }
        if files.len() >= MAX_FILES {
            return Err(ImportError::TooLarge);
        }

        let mut source = String::new();
        let read = entry
            .take(MAX_FILE_BYTES + 1)
            .read_to_string(&mut source)
            .map_err(|error| ImportError::Invalid(error.to_string()))?;
        total += read as u64;
        if read as u64 > MAX_FILE_BYTES || total > MAX_TOTAL_BYTES {
            return Err(ImportError::TooLarge);
        }
        files.push((slashes(&name), source));
    }

    Ok(plan(files))
}

pub fn from_folder(folder: &Path) -> Result<Plan, ImportError> {
    let mut files = Vec::new();
    let mut total = 0u64;
    let mut pending = vec![folder.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let entries = std::fs::read_dir(&directory).map_err(|error| ImportError::Invalid(error.to_string()))?;
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else { continue };
            let relative = path.strip_prefix(folder).unwrap_or(&path).to_path_buf();
            if is_hidden(&relative) {
                continue;
            }
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file() && is_markdown(&path) {
                if files.len() >= MAX_FILES {
                    return Err(ImportError::TooLarge);
                }
                let size = entry.metadata().map(|metadata| metadata.len()).unwrap_or(u64::MAX);
                total += size;
                if size > MAX_FILE_BYTES || total > MAX_TOTAL_BYTES {
                    return Err(ImportError::TooLarge);
                }
                let source = std::fs::read_to_string(&path).map_err(|error| ImportError::Invalid(error.to_string()))?;
                files.push((slashes(&relative), source));
            }
        }
    }
    files.sort();

    Ok(plan(files))
}

fn plan(files: Vec<(String, String)>) -> Plan {
    Plan {
        source: "markdown".to_owned(),
        items: files.into_iter().map(|(name, source)| item(&name, &source)).collect(),
    }
}

fn item(name: &str, source: &str) -> Item {
    let (front, body) = front_matter(source);
    let field = |key: &str| {
        front
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.clone())
    };

    let stem = name
        .rsplit('/')
        .next()
        .unwrap_or(name)
        .trim_end_matches(".markdown")
        .trim_end_matches(".md");
    let slug = field("slug").unwrap_or_else(|| stem.to_owned());
    let title = field("title").unwrap_or_else(|| stem.replace(['-', '_'], " "));
    let status = match field("status").as_deref().map(str::to_lowercase).as_deref() {
        Some("published" | "publish" | "live") => PageStatus::Published,
        Some(_) => PageStatus::Draft,
        None if field("draft").as_deref() == Some("true") => PageStatus::Draft,
        None => PageStatus::Published,
    };
    let kind = match field("type").as_deref() {
        Some("post") => ItemKind::Post,
        _ => ItemKind::Page,
    };

    Item {
        kind,
        external_id: name.to_owned(),
        parent_external_id: None,
        title,
        slug,
        excerpt: None,
        description: field("description"),
        body: Body::Markdown(body.trim().to_owned()),
        status,
        published_at: field("date").and_then(|date| date_of(&date)),
        tags: field("tags").map(|tags| list(&tags)).unwrap_or_default(),
        author_email: field("author").filter(|author| author.contains('@')),
        featured_image: None,
        old_paths: Vec::new(),
    }
}

/// `---`-fenced `key: value` lines; lists as `[a, b]`, `a, b` or `- a` lines under the key.
fn front_matter(source: &str) -> (Vec<(String, String)>, &str) {
    let source = source.trim_start_matches('\u{feff}');
    let Some(rest) = source.strip_prefix("---").filter(|rest| rest.starts_with(['\n', '\r'])) else {
        return (Vec::new(), source);
    };
    let Some(end) = rest.find("\n---") else {
        return (Vec::new(), source);
    };
    let (header, body) = rest.split_at(end);
    let body = body["\n---".len()..].trim_start_matches(['-']);

    let mut fields: Vec<(String, String)> = Vec::new();
    for line in header.lines() {
        if let Some(item) = line.trim().strip_prefix("- ") {
            if let Some((_, value)) = fields.last_mut() {
                if !value.is_empty() {
                    value.push_str(", ");
                }
                value.push_str(unquote(item));
            }
            continue;
        }
        if let Some((key, value)) = line.split_once(':') {
            fields.push((key.trim().to_lowercase(), unquote(value.trim()).to_owned()));
        }
    }

    (fields, body)
}

fn unquote(value: &str) -> &str {
    value.trim().trim_matches('"').trim_matches('\'')
}

fn list(value: &str) -> Vec<String> {
    value
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .split(',')
        .map(|item| unquote(item).to_owned())
        .filter(|item| !item.is_empty())
        .collect()
}

/// `2024-05-01`, or a full RFC 3339 time.
fn date_of(value: &str) -> Option<Timestamp> {
    value
        .parse::<Timestamp>()
        .ok()
        .or_else(|| format!("{}T00:00:00Z", value.get(..10)?).parse().ok())
}

fn is_markdown(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("md") || extension.eq_ignore_ascii_case("markdown"))
}

fn is_hidden(path: &Path) -> bool {
    path.components()
        .any(|part| part.as_os_str().to_string_lossy().starts_with(['.', '_']))
}

fn slashes(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_1_front_matter_sets_the_fields() {
        let item = item(
            "notes/hello-world.md",
            "---\ntitle: \"Hello, world\"\nslug: hello\nstatus: draft\ndate: 2024-05-01\ntags: [Rust, News]\ndescription: First post\n---\n\n# Hi\n",
        );

        assert_eq!(item.title, "Hello, world");
        assert_eq!(item.slug, "hello");
        assert_eq!(item.status, PageStatus::Draft);
        assert_eq!(item.tags, ["Rust", "News"]);
        assert_eq!(item.description.as_deref(), Some("First post"));
        assert!(item.published_at.is_some());
        assert!(matches!(item.body, Body::Markdown(ref body) if body == "# Hi"));
    }

    #[test]
    fn import_1_files_without_front_matter_use_their_name() {
        let item = item("about-us.md", "Just text.");

        assert_eq!((item.title.as_str(), item.slug.as_str()), ("about us", "about-us"));
        assert_eq!(item.status, PageStatus::Published);
    }

    #[test]
    fn import_1_yaml_lists_become_tags() {
        let item = item("a.md", "---\ntags:\n  - One\n  - Two\n---\nx");

        assert_eq!(item.tags, ["One", "Two"]);
    }
}
