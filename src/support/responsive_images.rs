//! Responsive images for rendered pages, like `nuxt/image`. A Markdown image from the media library
//! (`/storage/media/{directory}/{variant}.{ext}`) becomes an `<img>` with a `srcset` of the thumbnail
//! and large versions, `sizes`, its real `width`/`height` (so the page doesn't jump as it loads) and
//! lazy loading. Other images only get lazy loading.
//!
//! This runs on HTML the sanitizer has already cleaned, and the attributes it adds come from the
//! media table, never from the page's text.

use crate::models::Media;
use crate::support::images::{LARGE, THUMB};

const MEDIA_PREFIX: &str = "/storage/media/";
/// The article column is 48rem wide at most; below that, images span the screen.
const SIZES: &str = "(min-width: 48rem) 48rem, 100vw";

pub async fn enhance(html: &str) -> laravel::Result<String> {
    let directories: Vec<String> = images(html)
        .filter_map(|tag| src(tag).and_then(directory_of))
        .map(str::to_owned)
        .collect();

    let media = match directories.is_empty() {
        true => Vec::new(),
        false => Media::query().filter(Media::directory.is_in(directories)).get().await?,
    };

    let mut output = String::with_capacity(html.len() + 256);
    let mut rest = html;

    while let Some(start) = rest.find("<img ") {
        let Some(length) = rest[start..].find('>') else {
            break;
        };
        let tag = &rest[start..start + length + 1];

        output.push_str(&rest[..start]);
        output.push_str(&rewrite(tag, &media));
        rest = &rest[start + length + 1..];
    }
    output.push_str(rest);

    Ok(output)
}

fn images(html: &str) -> impl Iterator<Item = &str> {
    html.match_indices("<img ").filter_map(move |(start, _)| {
        let length = html[start..].find('>')?;
        Some(&html[start..=start + length])
    })
}

fn src(tag: &str) -> Option<&str> {
    let start = tag.find(" src=\"")? + 6;
    let length = tag[start..].find('"')?;
    Some(&tag[start..start + length])
}

/// `abc123` from `/storage/media/abc123/large.jpg`.
fn directory_of(src: &str) -> Option<&str> {
    let path = src.strip_prefix(MEDIA_PREFIX)?;
    let (directory, file) = path.split_once('/')?;
    let valid =
        !directory.is_empty() && directory.bytes().all(|byte| byte.is_ascii_alphanumeric()) && !file.contains('/');

    valid.then_some(directory)
}

fn rewrite(tag: &str, media: &[Media]) -> String {
    let body = tag.trim_end_matches('>').trim_end_matches('/').trim_end();
    let lazy = r#" loading="lazy" decoding="async""#;

    let Some(item) = src(tag)
        .and_then(directory_of)
        .and_then(|directory| media.iter().find(|item| item.directory == directory))
    else {
        return format!("{body}{lazy}>");
    };

    let urls = item.urls();
    let (thumb_width, _) = fit(item, THUMB);
    let (large_width, large_height) = fit(item, LARGE);

    // Point src at the large version (whichever variant the author linked) and describe both.
    let body = body.replacen(
        &format!(" src=\"{}\"", src(tag).unwrap_or_default()),
        &format!(" src=\"{}\"", urls.large),
        1,
    );

    format!(
        r#"{body} srcset="{} {thumb_width}w, {} {large_width}w" sizes="{SIZES}" width="{large_width}" height="{large_height}"{lazy}>"#,
        urls.thumb, urls.large,
    )
}

/// A variant's size: the original scaled down so its longest side is at most `max`.
fn fit(media: &Media, max: u32) -> (u32, u32) {
    let (width, height) = (media.width.max(1) as f64, media.height.max(1) as f64);
    let scale = (f64::from(max) / width.max(height)).min(1.0);

    ((width * scale).round() as u32, (height * scale).round() as u32)
}

#[cfg(test)]
mod tests {
    use super::{directory_of, src};

    #[test]
    fn media_4_only_media_library_paths_are_recognised() {
        assert_eq!(directory_of("/storage/media/01abc/large.jpg"), Some("01abc"));
        assert_eq!(directory_of("/storage/media/01abc/thumb.png"), Some("01abc"));
        assert_eq!(directory_of("/storage/media/../etc/passwd"), None);
        assert_eq!(directory_of("/storage/media/a/b/c.jpg"), None);
        assert_eq!(directory_of("https://example.com/storage/media/01abc/large.jpg"), None);
        assert_eq!(src(r#"<img src="/x.png" alt="x">"#), Some("/x.png"));
    }
}
