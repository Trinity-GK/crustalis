//! The core's other tools: an overview of the site, tags, media, people, settings, the audit log
//! and system status.

use laravel::model::update;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Effect, Tool, ToolFuture, args, limit};
use crate::http::handlers::admin::pages::escape_like;
use crate::models::{AuditLog, Media, Page, Permission, Role, Tag, User, role};
use crate::modules;
use crate::support::audit::Entry;
use crate::support::content_types::{self, Action};
use crate::support::{deployment_checks, queue_info, settings, sites};

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "site_overview",
        title: "Site overview",
        description: "Start here: the site's name and languages, the content types and how many items each has, the installed modules, and what you're allowed to do.",
        input: r#"{"type":"object","properties":{}}"#,
        effect: Effect::Read,
        permission: None,
        run: overview,
    },
    Tool {
        name: "media_list",
        title: "List media",
        description: "Lists images and documents in the media library, newest first, with their alt text and URLs. Search by file name or alt text; `missing_alt` lists images without alt text.",
        input: r#"{"type":"object","properties":{"search":{"type":"string"},"missing_alt":{"type":"boolean"},"limit":{"type":"integer","minimum":1,"maximum":100},"offset":{"type":"integer","minimum":0}}}"#,
        effect: Effect::Read,
        permission: Some(Permission::MediaManage),
        run: media_list,
    },
    Tool {
        name: "media_update",
        title: "Edit an image's alt text or caption",
        description: "Sets the alt text (what screen readers say; describe the image) and the caption of a media item.",
        input: r#"{"type":"object","properties":{"id":{"type":"integer"},"alt":{"type":["string","null"],"maxLength":255},"caption":{"type":["string","null"],"maxLength":1000}},"required":["id"]}"#,
        effect: Effect::Write,
        permission: Some(Permission::MediaManage),
        run: media_update,
    },
    Tool {
        name: "users_list",
        title: "List people",
        description: "Lists accounts with their role, whether they use two-factor authentication and whether they're suspended. Search by name or email.",
        input: r#"{"type":"object","properties":{"search":{"type":"string"},"role":{"type":"string"},"limit":{"type":"integer","minimum":1,"maximum":100},"offset":{"type":"integer","minimum":0}}}"#,
        effect: Effect::Read,
        permission: Some(Permission::UsersManage),
        run: users,
    },
    Tool {
        name: "audit_log",
        title: "Read the audit log",
        description: "The latest entries in the audit log: who did what and when. Filter by event (such as page.published) or by the person's id.",
        input: r#"{"type":"object","properties":{"event":{"type":"string"},"actor_id":{"type":"integer"},"limit":{"type":"integer","minimum":1,"maximum":100}}}"#,
        effect: Effect::Read,
        permission: Some(Permission::AuditView),
        run: audit,
    },
    Tool {
        name: "settings_get",
        title: "Read the site settings",
        description: "The site's settings from Admin → Settings: name, tagline, contact address, footer and publishing rules.",
        input: r#"{"type":"object","properties":{}}"#,
        effect: Effect::Read,
        permission: Some(Permission::SettingsManage),
        run: site_settings,
    },
    Tool {
        name: "tags_list",
        title: "List tags",
        description: "This site's tags with how many pages and posts carry each, most used first, so new content can reuse an existing tag instead of a near-duplicate. Set tags with content_create or content_update.",
        input: r#"{"type":"object","properties":{"search":{"type":"string"},"limit":{"type":"integer","minimum":1,"maximum":100}}}"#,
        effect: Effect::Read,
        permission: None,
        run: tags,
    },
    Tool {
        name: "system_status",
        title: "System status",
        description: "The CMS version, queued and failed background jobs, and problems the modules report in their configuration.",
        input: r#"{"type":"object","properties":{}}"#,
        effect: Effect::Read,
        permission: Some(Permission::SystemManage),
        run: system,
    },
];

#[derive(Deserialize)]
struct Search {
    search: Option<String>,
    #[serde(default)]
    missing_alt: bool,
    role: Option<String>,
    limit: Option<u64>,
    offset: Option<u64>,
}

fn search_pattern(search: Option<&str>) -> Option<String> {
    search
        .map(str::trim)
        .filter(|search| !search.is_empty())
        .map(|search| format!("%{}%", escape_like(search)))
}

fn overview(user: &User, _input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let config = laravel::config();
        let site = settings::current().await?;

        let mut types = Vec::new();
        for kind in content_types::all() {
            if !kind.allows(user, Action::View).await? {
                continue;
            }
            let items = Page::on_site()
                .filter(Page::content_type.eq(kind.key) & Page::deleted_at.is_null())
                .count()
                .await?;
            types.push(json!({
                "key": kind.key,
                "name": kind.plural,
                "items": items,
                // Each with its kind and limits (`max`, `options`, `types`), so the assistant sends values that fit.
                "fields": kind.fields,
                "you_may": {
                    "create": kind.allows(user, Action::Create).await?,
                    "edit": kind.allows(user, Action::Edit).await?,
                    "publish": kind.allows(user, Action::Publish).await?,
                    "delete": kind.allows(user, Action::Delete).await?,
                },
            }));
        }

        let modules: Vec<Value> = modules::manifests()
            .iter()
            .map(|(name, manifest)| {
                let description = serde_json::from_str::<Value>(manifest)
                    .ok()
                    .and_then(|manifest| manifest["description"].as_str().map(str::to_owned));
                let on = modules::installed()
                    .iter()
                    .any(|module| module.name() == *name && module.enabled(&config));
                json!({ "name": name, "on": on, "description": description })
            })
            .collect();

        let held = role::permissions_for(user.role_here().await?).await?;
        let locales = crate::support::i18n::locales();

        Ok(json!({
            "site": { "id": sites::current_id(), "name": site.site_name, "tagline": site.tagline },
            "languages": { "default": locales.content_default(), "all": locales.supported() },
            "content_types": types,
            "modules": modules,
            "you": { "id": user.id, "name": user.name, "role": user.role_here().await?, "permissions": held.iter().map(|permission| permission.key()).collect::<Vec<_>>() },
            "markdown": "Bodies are Markdown. Module blocks are fenced code blocks named after the block, such as ```form.",
        }))
    })
}

fn media_list(_user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let filters: Search = args(input)?;
        let mut query = Media::in_library();
        if let Some(pattern) = search_pattern(filters.search.as_deref()) {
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

fn users(_user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let filters: Search = args(input)?;
        let mut query = User::query();
        if let Some(pattern) = search_pattern(filters.search.as_deref()) {
            query = query.filter(User::name.like(pattern.clone()) | User::email.like(pattern));
        }
        if let Some(role) = filters.role {
            query = query.filter(User::role.eq(role));
        }
        let total = query.clone().count().await?;
        let roles = Role::all().await?;
        let items: Vec<Value> = query
            .order_by(User::id.desc())
            .offset(filters.offset.unwrap_or(0))
            .limit(limit(filters.limit))
            .get()
            .await?
            .into_iter()
            .map(|person| {
                let role = roles
                    .iter()
                    .find(|role| role.key == person.role)
                    .map_or(person.role.clone(), |role| role.name.clone());
                json!({
                    "id": person.id,
                    "name": person.name,
                    "email": person.email,
                    "role": role,
                    "two_factor": person.has_two_factor(),
                    "email_confirmed": person.email_verified_at.is_some(),
                    "suspended": person.is_suspended(),
                    "joined": person.created_at,
                })
            })
            .collect();
        Ok(json!({ "total": total, "items": items }))
    })
}

#[derive(Deserialize)]
struct AuditFilters {
    event: Option<String>,
    actor_id: Option<u64>,
    limit: Option<u64>,
}

fn audit(_user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let filters: AuditFilters = args(input)?;
        let mut query = AuditLog::on_site();
        if let Some(event) = filters.event {
            query = query.filter(AuditLog::event.eq(event));
        }
        if let Some(actor) = filters.actor_id {
            query = query.filter(AuditLog::actor_id.eq(actor));
        }
        let entries: Vec<Value> = query
            .order_by(AuditLog::id.desc())
            .limit(limit(filters.limit))
            .get()
            .await?
            .into_iter()
            .map(|entry| {
                json!({
                    "at": entry.created_at,
                    "event": entry.event,
                    "description": entry.description,
                    "actor_id": entry.actor_id,
                    "subject": entry.subject_type.map(|kind| json!({ "type": kind, "id": entry.subject_id })),
                    "details": entry.properties,
                })
            })
            .collect();
        Ok(json!({ "entries": entries }))
    })
}

fn site_settings(_user: &User, _input: Value) -> ToolFuture<'_> {
    Box::pin(async move { Ok(serde_json::to_value(&*settings::current().await?)?) })
}

fn system(_user: &User, _input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let checks: Vec<Value> = deployment_checks::module_checks(&laravel::config())
            .into_iter()
            .map(|check| json!({ "module": check.module, "level": check.level, "message": check.message }))
            .collect();
        Ok(json!({
            "version": env!("CARGO_PKG_VERSION"),
            "queue": { "pending": queue_info::pending().await?, "failed": queue_info::failed().await? },
            "checks": checks,
        }))
    })
}

#[derive(Deserialize)]
struct TagFilters {
    search: Option<String>,
    limit: Option<u64>,
}

fn tags(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let filters: TagFilters = args(input)?;
        laravel::abort_unless(
            content_types::PAGE.allows(user, Action::View).await? || any_type_visible(user).await?,
            403,
        )?;
        let mut query = Tag::on_site();
        if let Some(search) = filters
            .search
            .as_deref()
            .map(str::trim)
            .filter(|search| !search.is_empty())
        {
            query = query.filter(Tag::name.like(format!("%{}%", escape_like(search))));
        }
        let mut tags = Vec::new();
        for tag in query.get().await? {
            let used = tag.pages().count().await?;
            tags.push((used, tag));
        }
        tags.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
        let tags: Vec<Value> = tags
            .into_iter()
            .take(limit(filters.limit) as usize)
            .map(|(used, tag)| json!({ "name": tag.name, "slug": tag.slug, "used_by": used }))
            .collect();
        Ok(json!({ "tags": tags }))
    })
}

async fn any_type_visible(user: &User) -> laravel::Result<bool> {
    for kind in content_types::all() {
        if kind.allows(user, Action::View).await? {
            return Ok(true);
        }
    }
    Ok(false)
}
