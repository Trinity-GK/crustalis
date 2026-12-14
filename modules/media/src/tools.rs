//! The media library's tools for AI assistants (docs/ai-assistants.md): list files, and edit an
//! image's alt text or caption.

use laravel::model::update;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::models::Media;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::queries::escape_like;
use cms_kernel::tools::{Effect, Tool, ToolFuture, args, limit};

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "media_list",
        title: "List media",
        description: "Lists images and documents in the media library, newest first, with their alt text and URLs. Search by file name or alt text; `missing_alt` lists images without alt text.",
        input: r#"{"type":"object","properties":{"search":{"type":"string"},"missing_alt":{"type":"boolean"},"limit":{"type":"integer","minimum":1,"maximum":100},"offset":{"type":"integer","minimum":0}}}"#,
        effect: Effect::Read,
        permission: Some(crate::MANAGE),
        run: media_list,
    },
    Tool {
        name: "media_update",
        title: "Edit an image's alt text or caption",
        description: "Sets the alt text (what screen readers say; describe the image) and the caption of a media item.",
        input: r#"{"type":"object","properties":{"id":{"type":"integer"},"alt":{"type":["string","null"],"maxLength":255},"caption":{"type":["string","null"],"maxLength":1000}},"required":["id"]}"#,
        effect: Effect::Write,
        permission: Some(crate::MANAGE),
        run: media_update,
    },
];

#[derive(Deserialize)]
struct Search {
    search: Option<String>,
    #[serde(default)]
    missing_alt: bool,
    limit: Option<u64>,
    offset: Option<u64>,
}

fn media_list(_user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let filters: Search = args(input)?;
        let mut query = Media::in_library();
        let pattern = filters
            .search
            .as_deref()
            .map(str::trim)
            .filter(|search| !search.is_empty())
            .map(|search| format!("%{}%", escape_like(search)));
        if let Some(pattern) = pattern {
            query = query.filter(Media::original_name.like(pattern.clone()) | Media::alt.like(pattern));
        }
        if filters.missing_alt {
            query = query.filter(Media::width.gt(0) & (Media::alt.is_null() | Media::alt.eq("")));
        }
        let total = query.clone().count().await?;
        let items: Vec<Value> = query
            .order_by(Media::id.desc())
            .offset(filters.offset.unwrap_or(0))
            .limit(limit(filters.limit))
            .get()
            .await?
            .into_iter()
            .map(|media| {
                json!({
                    "id": media.id,
                    "name": media.original_name,
                    "type": media.mime,
                    "size": media.size,
                    "width": media.width,
                    "height": media.height,
                    "alt": media.alt,
                    "caption": media.caption,
                    "url": media.urls().large,
                    "markdown": media.is_image().then(|| format!("![{}]({})", media.alt.clone().unwrap_or_default(), media.urls().large)),
                })
            })
            .collect();
        Ok(json!({ "total": total, "items": items }))
    })
}

#[derive(Deserialize)]
struct MediaText {
    id: u64,
    #[serde(default, with = "double_option")]
    alt: Option<Option<String>>,
    #[serde(default, with = "double_option")]
    caption: Option<Option<String>>,
}

/// Tells a field left out (`None`) from one sent as null (`Some(None)`).
mod double_option {
    use serde::{Deserialize, Deserializer};

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Option<String>>, D::Error> {
        Option::<String>::deserialize(deserializer).map(Some)
    }
}

fn media_update(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let text: MediaText = args(input)?;
        let too_long = |value: &Option<Option<String>>, max: usize| {
            value
                .as_ref()
                .and_then(Option::as_ref)
                .is_some_and(|value| value.chars().count() > max)
        };
        if too_long(&text.alt, 255) {
            return Err(laravel::abort_with(422, "The alt text may be at most 255 characters."));
        }
        if too_long(&text.caption, 1000) {
            return Err(laravel::abort_with(422, "The caption may be at most 1000 characters."));
        }

        let mut media = Media::in_library()
            .find(text.id)
            .await?
            .ok_or_else(|| laravel::abort(404))?;
        let alt = text
            .alt
            .unwrap_or_else(|| media.alt.clone())
            .filter(|alt| !alt.trim().is_empty());
        let caption = text
            .caption
            .unwrap_or_else(|| media.caption.clone())
            .filter(|caption| !caption.trim().is_empty());
        update!(media { alt, caption }).await?;

        Entry::new(
            "media.updated",
            format!("Edited the alt text or caption of “{}”", media.original_name),
        )
        .by(user.id)
        .on("media", media.id)
        .record()
        .await;

        Ok(json!({ "id": media.id, "alt": media.alt, "caption": media.caption }))
    })
}
