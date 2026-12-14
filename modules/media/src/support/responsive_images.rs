//! Responsive images for rendered pages, like `nuxt/image`. A Markdown image from the media library
//! (`/storage/media/{directory}/{variant}.{ext}`) becomes a `<picture>`: a `srcset` in each format
//! `IMAGE_FORMATS` offers (AVIF first), then the image's own format, all at the widths `/img` makes on demand
//! (see `handlers::image_variants`), with `sizes`, its real `width`/`height` (so the page doesn't
//! jump as it loads) and lazy loading. Other images only get lazy loading.
//!
//! This runs on HTML the sanitizer has already cleaned, and the attributes it adds come from the
//! media table, never from the page's text.

use crate::models::Media;
use crate::support::image_providers;
use crate::support::images::{LARGE, VariantFormat};
use cms_kernel::config::cms::Cms;

/// Where media used to live, and still does on the local public disk; links saved in pages keep
/// working after media moves to an object store.
const LOCAL_PREFIX: &str = "/storage/media/";
/// The article column is 48rem wide at most; below that, images span the screen.
const SIZES: &str = "(min-width: 48rem) 48rem, 100vw";
/// Wide enough for the column on a 2× screen.
const MAX_WIDTH: u32 = 1920;

pub async fn enhance(html: &str) -> laravel::Result<String> {
    let remote = laravel::config()
        .section::<Cms>()
        .media_url
        .as_deref()
        .map(|url| format!("{}/media/", url.trim_end_matches('/')));
    let remote = remote.as_deref();

    let directories: Vec<String> = images(html)
        .filter_map(|tag| src(tag).and_then(|src| directory_of(src, remote)))
        .map(str::to_owned)
        .collect();

    let media = match directories.is_empty() {
        true => Vec::new(),
        false => Media::query().filter(Media::directory.is_in(directories)).get().await?,
    };

    let mut output = String::with_capacity(html.len() + 256);
    let mut rest = html;

    while let Some(start) = rest.find("<img ") {
        let Some(length) = tag_end(&rest[start..]) else {
            break;
        };
        let tag = &rest[start..start + length + 1];

        output.push_str(&rest[..start]);
        output.push_str(&rewrite(tag, &media, remote));
        rest = &rest[start + length + 1..];
    }
    output.push_str(rest);

    Ok(output)
}

fn images(html: &str) -> impl Iterator<Item = &str> {
    html.match_indices("<img ").filter_map(move |(start, _)| {
        let length = tag_end(&html[start..])?;
        Some(&html[start..=start + length])
    })
}

/// Where the tag at the start of `html` closes: the first `>` outside a quoted attribute value. The
/// sanitizer escapes `>` in values today, but splitting a tag inside one would let the rest of the
/// value through as markup, so this doesn't rely on it.
fn tag_end(html: &str) -> Option<usize> {
    let mut quoted = false;

    html.bytes().position(|byte| {
        if byte == b'"' {
            quoted = !quoted;
        }
        byte == b'>' && !quoted
    })
}

fn src(tag: &str) -> Option<&str> {
    let start = tag.find(" src=\"")? + 6;
    let length = tag[start..].find('"')?;
    Some(&tag[start..start + length])
}

/// `abc123` from `/storage/media/abc123/large.jpg`.
/// `remote` is `{MEDIA_URL}/media/` when media lives on an object store.
fn directory_of<'a>(src: &'a str, remote: Option<&str>) -> Option<&'a str> {
    let path = src
        .strip_prefix(LOCAL_PREFIX)
        .or_else(|| remote.and_then(|prefix| src.strip_prefix(prefix)))?;
    let (directory, file) = path.split_once('/')?;
    let valid =
        !directory.is_empty() && directory.bytes().all(|byte| byte.is_ascii_alphanumeric()) && !file.contains('/');

    valid.then_some(directory)
}

fn rewrite(tag: &str, media: &[Media], remote: Option<&str>) -> String {
    let body = tag.trim_end_matches('>').trim_end_matches('/').trim_end();
    let lazy = r#" loading="lazy" decoding="async""#;

    let Some(item) = src(tag)
        .and_then(|src| directory_of(src, remote))
        .and_then(|directory| media.iter().find(|item| item.directory == directory))
    else {
        return format!("{body}{lazy}>");
    };

    let (large_width, large_height) = fit(item, LARGE);

    // Point src at the large version (whichever variant the author linked), for browsers without
    // srcset, and let the others pick a width. A cropped image's stored copies show all of it, so
    // its fallback is a cropped copy too.
    let fallback = match item.crop() {
        Some(_) => image_providers::url(item, LARGE, VariantFormat::Original),
        None => item.urls().large,
    };
    let body = body.replacen(
        &format!(" src=\"{}\"", src(tag).unwrap_or_default()),
        &format!(" src=\"{fallback}\""),
        1,
    );
    let img = format!(
        r#"{body} srcset="{}" sizes="{SIZES}" width="{large_width}" height="{large_height}"{lazy}>"#,
        item.srcset(VariantFormat::Original, MAX_WIDTH),
    );

    let sources: String = item
        .formats()
        .into_iter()
        .map(|format| {
            let mime = match format {
                VariantFormat::Avif => "image/avif",
                _ => "image/webp",
            };
            format!(
                r#"<source type="{mime}" srcset="{}" sizes="{SIZES}">"#,
                item.srcset(format, MAX_WIDTH)
            )
        })
        .collect();

    match sources.is_empty() {
        true => img,
        false => format!("<picture>{sources}{img}</picture>"),
    }
}

/// A variant's size: the original (after any crop) scaled down so its longest side is at most `max`.
fn fit(media: &Media, max: u32) -> (u32, u32) {
    let (width, height) = media.shown_size();
    let (width, height) = (f64::from(width), f64::from(height));
    let scale = (f64::from(max) / width.max(height)).min(1.0);

    ((width * scale).round() as u32, (height * scale).round() as u32)
}

#[cfg(test)]
mod tests {
    use super::{directory_of, src, tag_end};

    #[test]
    fn a_closing_bracket_inside_an_attribute_does_not_end_the_tag() {
        let html = r#"<img alt="a><svg onload=alert(1)>" src="/x.jpg"><p>after</p>"#;

        assert_eq!(tag_end(html), html.find("<p>").map(|at| at - 1));
        assert_eq!(tag_end("<img src=\"/x.jpg\">"), Some(17));
    }

    #[test]
    fn media_4_only_media_library_paths_are_recognised() {
        assert_eq!(directory_of("/storage/media/01abc/large.jpg", None), Some("01abc"));
        assert_eq!(directory_of("/storage/media/01abc/thumb.png", None), Some("01abc"));
        assert_eq!(directory_of("/storage/media/../etc/passwd", None), None);
        assert_eq!(directory_of("/storage/media/a/b/c.jpg", None), None);
        assert_eq!(
            directory_of("https://example.com/storage/media/01abc/large.jpg", None),
            None
        );
        let cdn = Some("https://cdn.example.com/media/");
        assert_eq!(
            directory_of("https://cdn.example.com/media/01abc/large.jpg", cdn),
            Some("01abc")
        );
        assert_eq!(
            directory_of("https://evil.example.com/media/01abc/large.jpg", cdn),
            None
        );
        assert_eq!(src(r#"<img src="/x.png" alt="x">"#), Some("/x.png"));
    }
}
