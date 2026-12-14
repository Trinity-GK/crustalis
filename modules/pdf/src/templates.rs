//! PDF templates. Each starts as a [`Starter`] in code, from this module (the printable page) or
//! another that registers [`PdfHooks`]; staff change it under Admin → PDF templates, and every save
//! is kept as a [`Version`], the newest of which is used. Every template imports `site.typ`, made
//! here from the site's name, fonts and accent colour, and reads its data from `data.json`.

use laravel::model::model;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::Value;
use tokio::sync::Semaphore;
use ts_rs::TS;

use crate::markdown;
use crate::typesetting::{self, Files};
use cms_kernel::config::cms::Cms;
use cms_kernel::modules::{hooks, running, settings};
use cms_module_media::models::Media;

/// A template as a module ships it.
pub struct Starter {
    /// How code and the admin find it, unique among all modules': `page`, `receipt`.
    pub key: &'static str,
    pub name: &'static str,
    /// What it's for, under its name in the admin.
    pub description: &'static str,
    /// Typst markup.
    pub source: &'static str,
    /// The data the admin's preview fills it with, as [`render`] would get it.
    pub sample: fn() -> Value,
    /// Markdown the preview prints as its `body.typ`, for templates that include one.
    pub sample_markdown: &'static str,
}

/// What a module adds to PDFs. A module implements it, registers it in `Module::extend`
/// (`extensions.add::<dyn PdfHooks>(self)`), depends on this crate and lists `"requires": ["pdf"]`.
pub trait PdfHooks: Sync {
    fn templates(&self) -> &'static [Starter];
}

/// Every template a running module ships, this module's first.
pub fn starters() -> Vec<&'static Starter> {
    hooks::<dyn PdfHooks>(&running())
        .into_iter()
        .flat_map(|(_, hooks)| hooks.templates())
        .collect()
}

pub fn starter(key: &str) -> Option<&'static Starter> {
    starters().into_iter().find(|starter| starter.key == key)
}

/// A template staff have changed, on one site.
#[model(table = "pdf_templates", hooks)]
#[derive(TS)]
#[ts(export, rename = "PdfTemplate")]
pub struct Template {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub key: String,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(Template);

/// One save of a template. Versions are never changed: restoring one saves a copy as the newest.
#[model(table = "pdf_template_versions")]
#[derive(TS)]
#[ts(export, rename = "PdfTemplateVersion")]
pub struct Version {
    pub id: u64,
    pub template_id: u64,
    pub source: String,
    #[default]
    pub note: String,
    pub created_by: Option<u64>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

impl Template {
    pub async fn of(key: &str) -> laravel::Result<Option<Self>> {
        Self::on_site().filter(Self::key.eq(key)).first().await
    }

    pub async fn latest(&self) -> laravel::Result<Option<Version>> {
        Version::query()
            .filter(Version::template_id.eq(self.id))
            .order_by(Version::id.desc())
            .first()
            .await
    }
}

/// The markup the site uses for `starter`, and the saved version it comes from, if staff saved one.
pub async fn current(starter: &Starter) -> laravel::Result<(String, Option<u64>)> {
    let Some(template) = Template::of(starter.key).await? else {
        return Ok((starter.source.to_owned(), None));
    };
    Ok(match template.latest().await? {
        Some(version) => (version.source, Some(version.id)),
        None => (starter.source.to_owned(), None),
    })
}

/// A PDF of `starter` as the site uses it, filled with `data`. For modules: a receipt, a ticket.
/// A template that doesn't typeset (staff saved one that broke later, say) is a server error.
pub async fn render(starter: &Starter, data: &Value) -> laravel::Result<Vec<u8>> {
    let (source, _) = current(starter).await?;
    typeset(source, data, None)
        .await?
        .map_err(|problem| laravel::Error::msg(format!("PDF template `{}`: {problem}", starter.key)))
}

/// What a template makes of `data` and, for those that include `body.typ`, `markdown`: a PDF, or
/// the reason it couldn't.
pub async fn typeset(source: String, data: &Value, markdown: Option<&str>) -> laravel::Result<Result<Vec<u8>, String>> {
    let files = files(data, markdown).await?;
    blocking(move || typesetting::pdf(&source, files)).await
}

/// The first pages, as pictures, for the admin's preview.
pub async fn pictures(
    source: String,
    data: &Value,
    markdown: Option<&str>,
) -> laravel::Result<Result<Vec<Vec<u8>>, String>> {
    let files = files(data, markdown).await?;
    blocking(move || typesetting::pictures(&source, files, PREVIEW_PAGES)).await
}

/// Pages the preview shows.
const PREVIEW_PAGES: usize = 3;

/// Typesetting takes a processor for a moment: at most two at once, off the request threads.
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> laravel::Result<T> {
    static PERMITS: Semaphore = Semaphore::const_new(2);
    let _permit = PERMITS
        .acquire()
        .await
        .map_err(|_| laravel::Error::msg("pdf: typesetting closed"))?;
    laravel::task::spawn_blocking(work)
        .await
        .map_err(|error| laravel::Error::msg(format!("pdf: typesetting failed: {error}")))
}

/// Images a document loads at most; the rest print as their description.
const MOST_IMAGES: usize = 40;
/// The largest image read, in bytes.
const MOST_IMAGE_BYTES: u64 = 20 * 1024 * 1024;

async fn files(data: &Value, markdown: Option<&str>) -> laravel::Result<Files> {
    let mut files = Files::default();
    files.text("site.typ", site().await?);
    files.text(
        "data.json",
        serde_json::to_string(data).map_err(|error| laravel::Error::msg(error.to_string()))?,
    );

    let mut loaded: Vec<(String, String)> = Vec::new();
    if let Some(markdown) = markdown {
        for (index, source) in markdown::image_sources(markdown)
            .into_iter()
            .take(MOST_IMAGES)
            .enumerate()
        {
            if let Some((bytes, extension)) = image(&source).await? {
                let name = format!("{}.{extension}", index + 1);
                files.add(&format!("images/{name}"), bytes);
                loaded.push((source, name));
            }
        }
    }
    let site = cms_kernel::support::seo::site_base();
    let body = markdown
        .map(|markdown| {
            markdown::to_typst(
                markdown,
                |source| {
                    loaded
                        .iter()
                        .find(|(src, _)| src == source)
                        .map(|(_, name)| name.clone())
                },
                &site,
            )
        })
        .unwrap_or_default();
    files.text("body.typ", body);

    Ok(files)
}

/// A library image by its address on the site (`/storage/media/{directory}/…`), as its large
/// copy, with the extension Typst knows its format by. Other images aren't fetched.
async fn image(source: &str) -> laravel::Result<Option<(Vec<u8>, &'static str)>> {
    let remote = laravel::config()
        .section::<Cms>()
        .media_url
        .as_deref()
        .map(|url| format!("{}/media/", url.trim_end_matches('/')));
    let Some(path) = source
        .strip_prefix("/storage/media/")
        .or_else(|| remote.as_deref().and_then(|prefix| source.strip_prefix(prefix)))
    else {
        return Ok(None);
    };
    let Some(directory) = path
        .split('/')
        .next()
        .filter(|directory| !directory.is_empty() && directory.bytes().all(|byte| byte.is_ascii_alphanumeric()))
    else {
        return Ok(None);
    };
    let Some(media) = Media::query().filter(Media::directory.eq(directory)).first().await? else {
        return Ok(None);
    };
    let extension = match media.mime.as_str() {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/svg+xml" => "svg",
        _ => return Ok(None),
    };
    let disk = laravel::storage::disk(&media.disk)?;
    let bytes = match disk.get_with_limit(&media.path("large"), MOST_IMAGE_BYTES).await {
        Ok(bytes) => bytes,
        Err(_) => match disk.get_with_limit(&media.path("original"), MOST_IMAGE_BYTES).await {
            Ok(bytes) => bytes,
            Err(error) => {
                tracing::warn!(media = media.id, %error, "pdf: skipped an image it couldn't read");
                return Ok(None);
            }
        },
    };
    Ok(Some((bytes.to_vec(), extension)))
}

/// What every template imports: the site's look, and `base`, which sets a document in it.
async fn site() -> laravel::Result<String> {
    let chosen = settings::of("pdf".to_owned()).await?;
    let fonts = settings::of("fonts".to_owned()).await?;
    let site_name = cms_kernel::support::settings::current().await?.site_name.clone();
    let accent = colour(chosen.text("accent")).unwrap_or(crate::ACCENT);
    let paper = match chosen.text("paper") {
        "us-letter" => "us-letter",
        _ => "a4",
    };
    let family = |alias: &str| typesetting::family(alias);
    let body = family(fonts.text("body"));
    let heading = family(fonts.text("heading")).or_else(|| body.clone());
    let stack = |first: Option<String>| {
        let mut families: Vec<String> = first.into_iter().collect();
        families.push("Libertinus Serif".to_owned());
        format!(
            "({},)",
            families
                .iter()
                .map(|family| markdown::string(family))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    let language = cms_kernel::support::i18n::current();
    let language = language.split(['-', '_']).next().unwrap_or("en");

    Ok(format!(
        include_str!("../resources/typst/site.typ"),
        site_name = markdown::string(&site_name),
        site_url = markdown::string(&cms_kernel::support::seo::site_base()),
        accent = markdown::string(accent),
        body_font = stack(body),
        heading_font = stack(heading),
        paper = markdown::string(paper),
        language = markdown::string(language),
    ))
}

/// A colour as `#rrggbb`, when it is one.
pub fn colour(value: &str) -> Option<&str> {
    let hex = value.strip_prefix('#')?;
    (matches!(hex.len(), 3 | 6) && hex.bytes().all(|byte| byte.is_ascii_hexdigit())).then_some(value)
}

/// A template as the admin lists it.
#[derive(Serialize, TS)]
#[ts(export, rename = "PdfTemplateRow")]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub key: String,
    pub name: String,
    pub description: String,
    /// When staff last saved it; `None` while it's the module's own.
    #[ts(type = "string | null")]
    pub changed_at: Option<Timestamp>,
}

pub async fn rows() -> laravel::Result<Vec<Row>> {
    let saved = Template::on_site().get().await?;
    let mut rows = Vec::new();
    for starter in starters() {
        let changed_at = match saved.iter().find(|template| template.key == starter.key) {
            Some(template) => template.latest().await?.map(|version| version.created_at),
            None => None,
        };
        rows.push(Row {
            key: starter.key.to_owned(),
            name: starter.name.to_owned(),
            description: starter.description.to_owned(),
            changed_at,
        });
    }
    Ok(rows)
}

/// The newest saves of a template, for the editor's history.
pub async fn history(template: &Template) -> laravel::Result<Vec<Version>> {
    Version::query()
        .filter(Version::template_id.eq(template.id))
        .order_by(Version::id.desc())
        .limit(20)
        .get()
        .await
}
