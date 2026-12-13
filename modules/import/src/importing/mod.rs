//! Importing pages and posts from a WordPress export (WXR) or Markdown files with front matter.
//! A file is read into a [`Plan`] first, which [`summarise`] counts without changing anything
//! (the dry run), and [`apply`] then writes. Each item is remembered by where it came from, so
//! running the same import again updates what it made instead of adding copies. See
//! docs/importing.md.

pub mod downloads;
pub mod html;
pub mod markdown_files;
pub mod wxr;

use std::collections::HashMap;

use laravel::model::{create, update};
use laravel::queue::{Queueable, job};
use laravel::storage;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::models::{ContentImport, ContentImportLink, ContentImportRedirect};
use cms_kernel::models::{Media, User};
use cms_kernel::support::{content_cache, images};
use cms_module_pages::models::{Page, PageStatus};
use cms_module_pages::support::content_checks::{self, Draft};
use cms_module_pages::support::content_types::{self, Action, ContentType};
use cms_module_pages::support::page_paths;
use cms_module_pages::support::tags;

/// The disk uploaded import files wait on until their import has run.
pub const DISK: &str = "local";

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("The file is too large, or holds too many files.")]
    TooLarge,
    #[error("The file can't be read: {0}")]
    Invalid(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Page,
    Post,
}

impl ItemKind {
    fn content_type(self) -> &'static str {
        self.kind().key
    }

    fn kind(self) -> &'static ContentType {
        match self {
            Self::Page => &content_types::PAGE,
            Self::Post => &content_types::POST,
        }
    }
}

/// Who runs an import, and what they may do with what it brings in. From the console (`None`), it
/// may do everything.
async fn may(importer: Option<&User>, kind: ItemKind, action: Action) -> laravel::Result<bool> {
    match importer {
        Some(user) => kind.kind().allows(user, action).await,
        None => Ok(true),
    }
}

#[derive(Debug, Clone)]
pub enum Body {
    Html(String),
    Markdown(String),
}

/// A page or post as the other system described it.
#[derive(Debug, Clone)]
pub struct Item {
    pub kind: ItemKind,
    /// Its id there (a WordPress post id, a Markdown file's path), unique within the source.
    pub external_id: String,
    pub parent_external_id: Option<String>,
    pub title: String,
    pub slug: String,
    pub excerpt: Option<String>,
    pub description: Option<String>,
    pub body: Body,
    pub status: PageStatus,
    pub published_at: Option<Timestamp>,
    pub tags: Vec<String>,
    pub author_email: Option<String>,
    pub featured_image: Option<String>,
    /// Addresses it had on the old site, redirected to its new one.
    pub old_paths: Vec<String>,
}

/// Everything one file would import.
#[derive(Debug, Clone)]
pub struct Plan {
    /// Where the items come from, such as `wordpress:https://old.example.com` or `markdown`.
    pub source: String,
    pub items: Vec<Item>,
}

/// What an import would do (the dry run) or did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "ImportSummary")]
pub struct Summary {
    pub pages: u32,
    pub posts: u32,
    pub created: u32,
    pub updated: u32,
    pub images: u32,
    pub redirects: u32,
    /// Images that couldn't be fetched, with why (the first 20).
    pub problems: Vec<String>,
}

impl Summary {
    fn problem(&mut self, problem: String) {
        if self.problems.len() < 20 {
            self.problems.push(problem);
        }
    }
}

/// Reads an uploaded or given file: `wordpress` (a WXR .xml) or `markdown` (a .zip).
pub fn read(kind: &str, bytes: &[u8]) -> Result<Plan, ImportError> {
    match kind {
        "wordpress" => wxr::parse(bytes),
        _ => markdown_files::from_zip(bytes),
    }
}

/// The dry run: what [`apply`] would create and update, changing nothing.
pub async fn summarise(plan: &Plan) -> laravel::Result<Summary> {
    let mut summary = Summary::default();
    let mut images_seen = std::collections::HashSet::new();
    for item in &plan.items {
        count_kind(&mut summary, item.kind);
        match linked_page(&plan.source, &item.external_id).await? {
            Some(_) => summary.updated += 1,
            None => summary.created += 1,
        }
        let (_, images) = body_of(item);
        for address in images.into_iter().chain(item.featured_image.clone()) {
            if images_seen.insert(address) {
                summary.images += 1;
            }
        }
        summary.redirects += u32::try_from(item.old_paths.len()).unwrap_or(u32::MAX);
    }
    Ok(summary)
}

/// Writes the plan: creates or updates each page and post, downloads its images into the media
/// library, and remembers its old addresses. `fallback_author` writes what no user's email matches.
/// `importer` (`None` from the console) needs the right to publish what's published and to change
/// what an earlier import brought in; without it, items wait as drafts or are left as they are.
/// Only an admin's import (or the console's) is credited to other people. `progress` is told after
/// each item.
pub async fn apply(
    plan: &Plan,
    importer: Option<&User>,
    fallback_author: Option<u64>,
    mut progress: impl FnMut(usize) -> std::pin::Pin<Box<dyn Future<Output = laravel::Result<()>> + Send>>,
) -> laravel::Result<Summary> {
    let mut summary = Summary::default();
    let mut pages: HashMap<&str, u64> = HashMap::new();

    for (index, item) in plan.items.iter().enumerate() {
        count_kind(&mut summary, item.kind);
        let author = match importer {
            Some(user) if !user.is_admin() => Some(user.id),
            _ => author_of(item, fallback_author).await?,
        };

        let (mut body, images) = body_of(item);
        for address in &images {
            match media_for(&plan.source, address, author, &mut summary).await? {
                Some(media) => body = body.replace(address.as_str(), &media.urls().large),
                None => continue,
            }
        }
        let seo_image_id = match &item.featured_image {
            Some(address) => media_for(&plan.source, address, author, &mut summary)
                .await?
                .map(|media| media.id),
            None => None,
        };

        let existing = linked_page(&plan.source, &item.external_id).await?;
        if let Some(page) = &existing {
            let live = page.status == PageStatus::Published;
            if !may(importer, item.kind, Action::Edit).await?
                || (live && !may(importer, item.kind, Action::Publish).await?)
            {
                summary.problem(format!("“{}” was left as it is: you may not change it.", page.title));
                progress(index + 1).await?;
                continue;
            }
        }
        let slug = free_slug(&clean_slug(item), existing.as_ref().map(|page| page.id)).await?;
        let title: String = item.title.chars().take(255).collect();
        let title = if title.trim().is_empty() { slug.clone() } else { title };
        let excerpt = item
            .excerpt
            .as_ref()
            .map(|excerpt| excerpt.chars().take(500).collect::<String>());
        let seo_description = item
            .description
            .as_ref()
            .map(|description| description.chars().take(300).collect::<String>());
        // Where the site blocks publishing with errors, an item the checks object to waits as a draft.
        let status = match item.status {
            PageStatus::Published
                if content_checks::blocks_publishing(Draft {
                    title: title.clone(),
                    body: body.clone(),
                    excerpt: excerpt.clone(),
                    seo_title: None,
                    seo_description: seo_description.clone(),
                    has_share_image: seo_image_id.is_some(),
                    has_generated_card: cms_kernel::support::seo::draws_share_cards(),
                })
                .await? =>
            {
                summary.problem(format!(
                    "“{title}” was imported as a draft: the content checks found errors."
                ));
                PageStatus::Draft
            }
            PageStatus::Published if !may(importer, item.kind, Action::Publish).await? => {
                summary.problem(format!("“{title}” was imported as a draft: you may not publish it."));
                PageStatus::Draft
            }
            status => status,
        };
        let published_at = match status {
            PageStatus::Published => Some(item.published_at.unwrap_or_else(|| laravel::now().timestamp())),
            PageStatus::Draft => None,
        };
        let content_type = item.kind.content_type();

        let page = match existing {
            Some(mut page) => {
                let seo_image_id = seo_image_id.or(page.seo_image_id);
                update!(page {
                    content_type,
                    title: &title,
                    slug: &slug,
                    excerpt,
                    body: &body,
                    status,
                    published_at,
                    seo_description,
                    seo_image_id,
                })
                .await?;
                summary.updated += 1;
                page
            }
            None => {
                let page = create!(Page {
                    author_id: author,
                    content_type,
                    title: &title,
                    slug: &slug,
                    excerpt,
                    body: &body,
                    status,
                    published_at,
                    seo_description,
                    seo_image_id,
                })
                .await?;
                create!(ContentImportLink {
                    kind: "page",
                    source: &plan.source,
                    external_id: &item.external_id,
                    target_id: page.id,
                })
                .await?;
                summary.created += 1;
                page
            }
        };

        if !item.tags.is_empty() {
            page.tags().sync(tags::ids_for(&item.tags).await?).await?;
        }
        for path in &item.old_paths {
            remember_redirect(path, page.id).await?;
            summary.redirects += 1;
        }
        pages.insert(item.external_id.as_str(), page.id);

        progress(index + 1).await?;
    }

    for item in &plan.items {
        let (Some(parent), Some(&id)) = (&item.parent_external_id, pages.get(item.external_id.as_str())) else {
            continue;
        };
        let Some(&parent_id) = pages.get(parent.as_str()) else {
            continue;
        };
        if parent_id != id
            && page_paths::may_nest(Some(id), parent_id).await?
            && let Some(mut page) = Page::on_site().find(id).await?
        {
            update!(page {
                parent_id: Some(parent_id)
            })
            .await?;
        }
    }

    page_paths::rebuild().await?;
    content_cache::changed().await?;

    Ok(summary)
}

fn count_kind(summary: &mut Summary, kind: ItemKind) {
    match kind {
        ItemKind::Page => summary.pages += 1,
        ItemKind::Post => summary.posts += 1,
    }
}

/// The Markdown to store, and the absolute image addresses in it.
fn body_of(item: &Item) -> (String, Vec<String>) {
    match &item.body {
        Body::Html(source) => html::to_markdown(source),
        Body::Markdown(source) => (source.clone(), markdown_images(source)),
    }
}

/// `![alt](https://…)` addresses in Markdown, once each.
fn markdown_images(markdown: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = markdown;
    while let Some(start) = rest.find("![") {
        let tail = &rest[start + 2..];
        let Some(open) = tail.find("](") else { break };
        let after = &tail[open + 2..];
        let end = after.find([')', ' ']).unwrap_or(after.len());
        let address = &after[..end];
        if (address.starts_with("http://") || address.starts_with("https://")) && !found.iter().any(|a| a == address) {
            found.push(address.to_owned());
        }
        rest = &after[end..];
    }
    found
}

async fn linked_page(source: &str, external_id: &str) -> laravel::Result<Option<Page>> {
    let Some(link) = ContentImportLink::first_where(
        ContentImportLink::kind.eq("page")
            & ContentImportLink::source.eq(source)
            & ContentImportLink::external_id.eq(external_id),
    )
    .await?
    else {
        return Ok(None);
    };
    match Page::on_site().find(link.target_id).await? {
        Some(page) => Ok(Some(page)),
        None => {
            link.delete().await?;
            Ok(None)
        }
    }
}

async fn author_of(item: &Item, fallback: Option<u64>) -> laravel::Result<Option<u64>> {
    if let Some(email) = &item.author_email
        && let Some(user) = User::first_where(User::email.eq(email.to_lowercase())).await?
    {
        return Ok(Some(user.id));
    }
    Ok(fallback)
}

/// The library copy of the image at `address`, downloading it the first time. `None` (with the
/// reason in the summary) when it can't be fetched or isn't an image.
async fn media_for(
    source: &str,
    address: &str,
    author: Option<u64>,
    summary: &mut Summary,
) -> laravel::Result<Option<Media>> {
    let filter = ContentImportLink::kind.eq("media")
        & ContentImportLink::source.eq(source)
        & ContentImportLink::external_id.eq(address);
    if let Some(link) = ContentImportLink::first_where(filter).await?
        && let Some(media) = Media::find(link.target_id).await?
    {
        return Ok(Some(media));
    }

    let bytes = match downloads::image(address).await {
        Ok(bytes) => bytes,
        Err(problem) => {
            summary.problem(problem);
            return Ok(None);
        }
    };
    let processed = match images::process(bytes).await {
        Ok(processed) => processed,
        Err(error) => {
            summary.problem(format!("{address}: {error}"));
            return Ok(None);
        }
    };
    let name: String = address
        .rsplit('/')
        .next()
        .unwrap_or("image")
        .split('?')
        .next()
        .unwrap_or("image")
        .chars()
        .take(255)
        .collect();
    let media = images::store(processed, &name, None, author).await?;

    let external_id: String = address.chars().take(255).collect();
    ContentImportLink::query()
        .filter(
            ContentImportLink::kind.eq("media")
                & ContentImportLink::source.eq(source)
                & ContentImportLink::external_id.eq(&external_id),
        )
        .delete()
        .await?;
    create!(ContentImportLink {
        kind: "media",
        source,
        external_id: &external_id,
        target_id: media.id,
    })
    .await?;
    summary.images += 1;

    Ok(Some(media))
}

async fn remember_redirect(path: &str, page_id: u64) -> laravel::Result<()> {
    let path: String = path.chars().take(255).collect();
    ContentImportRedirect::query()
        .filter(ContentImportRedirect::path.eq(&path))
        .delete()
        .await?;
    create!(ContentImportRedirect { path: &path, page_id }).await?;
    Ok(())
}

/// Lowercase letters, digits and single dashes, as page slugs must be.
fn clean_slug(item: &Item) -> String {
    let source = if item.slug.trim().is_empty() {
        &item.title
    } else {
        &item.slug
    };
    let slug = slug_of(source);
    if slug.is_empty() {
        format!("{}-{}", item.kind.content_type(), slug_of(&item.external_id))
    } else {
        slug
    }
}

fn slug_of(text: &str) -> String {
    let slug = text
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    slug.chars()
        .take(200)
        .collect::<String>()
        .trim_end_matches('-')
        .to_owned()
}

/// `slug`, or `slug-2`, `slug-3`… when another page has it.
async fn free_slug(slug: &str, page: Option<u64>) -> laravel::Result<String> {
    let mut candidate = slug.to_owned();
    for number in 2.. {
        let taken = Page::on_site().filter(Page::slug.eq(&candidate)).first().await?;
        match taken {
            Some(other) if Some(other.id) != page => candidate = format!("{slug}-{number}"),
            _ => break,
        }
    }
    Ok(candidate)
}

/// Text without tags, for excerpts.
pub fn plain_text(html: &str) -> String {
    let text = ammonia::Builder::empty().clean(html).to_string();
    text.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The page an old address of imported content moved to, if it did.
pub async fn redirect_for(path: &str) -> laravel::Result<Option<String>> {
    let Some(redirect) = ContentImportRedirect::first_where(ContentImportRedirect::path.eq(path)).await? else {
        return Ok(None);
    };
    let page = Page::live().filter(Page::id.eq(redirect.page_id)).first().await?;
    Ok(page.map(|page| page.url_in("", page.address())))
}

/// Runs an uploaded import from the queue, recording its progress on the import as it goes.
#[derive(Queueable)]
pub struct RunImport {
    pub import: ContentImport,
}

#[job(tries = 1, timeout = 2.hours())]
impl RunImport {
    async fn handle(self) -> laravel::Result<()> {
        let mut import = self.import;
        update!(import {
            status: "running",
            processed: 0
        })
        .await?;

        match run(&import).await {
            Ok(summary) => {
                let summary = serde_json::to_string(&summary)?;
                update!(import {
                    status: "finished",
                    summary: Some(summary),
                })
                .await?;
            }
            Err(error) => {
                update!(import {
                    status: "failed",
                    error: Some(error.to_string()),
                })
                .await?;
            }
        }
        let _ = storage::disk(DISK)?.delete(&import.path).await;

        Ok(())
    }
}

async fn run(import: &ContentImport) -> laravel::Result<Summary> {
    let bytes = storage::disk(DISK)?
        .get_with_limit(&import.path, wxr::MAX_BYTES as u64)
        .await?;
    let plan = read(&import.kind, &bytes).map_err(|error| laravel::Error::msg(error.to_string()))?;
    let id = import.id;

    let importer = match import.user_id {
        Some(id) => Some(
            User::find(id)
                .await?
                .ok_or_else(|| laravel::Error::msg("The person who started the import is gone."))?,
        ),
        None => None,
    };
    apply(&plan, importer.as_ref(), import.fallback_author_id, move |processed| {
        Box::pin(async move {
            if let Some(mut import) = ContentImport::find(id).await? {
                update!(import {
                    processed: i32::try_from(processed).unwrap_or(i32::MAX),
                })
                .await?;
            }
            Ok(())
        })
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_4_markdown_images_are_found_once() {
        let found =
            markdown_images("![a](https://x.example/a.png) ![b](/local.png) ![c](https://x.example/a.png \"t\")");

        assert_eq!(found, ["https://x.example/a.png"]);
    }

    #[test]
    fn import_4_slugs_are_ascii_with_single_dashes() {
        assert_eq!(slug_of("Hello, World!"), "hello-world");
        assert_eq!(slug_of("%e3%81%93"), "e3-81-93");
        assert_eq!(slug_of("こんにちは"), "");
    }
}
