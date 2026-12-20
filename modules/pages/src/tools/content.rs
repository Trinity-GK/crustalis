//! Pages and items of the other content types (posts): find, read, write and trash them, through
//! the same code as the admin screens (`support::editing`).

use laravel::time::Timestamp;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::hooks::fields as page_fields;
use crate::models::{Page, PageChange, PageStatus, PageTranslation};
use crate::support::content_checks;
use crate::support::content_checks::saved_draft;
use crate::support::content_types::{self, Action, ContentType};
use crate::support::editing::{self, Changes, Saved};
use crate::support::slugs;
use cms_kernel::models::User;
use cms_kernel::support::queries::escape_like;
use cms_kernel::tools::{Effect, Tool, ToolFuture, args, limit};

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "content_list",
        title: "List pages and posts",
        description: "Lists pages or items of another content type (such as posts) on this site, newest change first. Filter by type, status and a search in titles and slugs. Use content_get for an item's text.",
        input: r#"{"type":"object","properties":{"type":{"type":"string","description":"Content type key: page (default), post, or another type site_overview lists."},"status":{"type":"string","enum":["draft","published"]},"search":{"type":"string"},"limit":{"type":"integer","minimum":1,"maximum":100},"offset":{"type":"integer","minimum":0}}}"#,
        effect: Effect::Read,
        permission: None,
        run: list,
    },
    Tool {
        name: "content_get",
        title: "Read a page or post",
        description: "Returns one page or post by id: its Markdown body, excerpt, status, SEO fields, tags, custom fields, translations (each with the `version` content_translate needs), pending changes and what the content checks find. Its `version` goes with content_update to avoid overwriting someone else's newer edit.",
        input: r#"{"type":"object","properties":{"id":{"type":"integer"}},"required":["id"]}"#,
        effect: Effect::Read,
        permission: None,
        run: get,
    },
    Tool {
        name: "content_create",
        title: "Create a page or post",
        description: "Creates a page or post as a draft (or published, if you may publish). The body is Markdown and may use the site's blocks. The slug is made from the title when left out. Publishing runs the content checks first.",
        input: r#"{"type":"object","properties":{"type":{"type":"string","description":"page (default), post, or another type site_overview lists."},"title":{"type":"string","maxLength":255},"slug":{"type":"string","description":"lowercase letters, digits and single dashes"},"body":{"type":"string","description":"Markdown"},"excerpt":{"type":"string","maxLength":500},"status":{"type":"string","enum":["draft","published"]},"published_at":{"type":"string","description":"ISO 8601; a future time schedules it"},"seo_title":{"type":"string","maxLength":120},"seo_description":{"type":"string","maxLength":300},"noindex":{"type":"boolean"},"parent_id":{"type":"integer","description":"Pages only: the page it sits under."},"tags":{"type":"array","items":{"type":"string"},"maxItems":10},"fields":{"type":"object","description":"Pages: module fields as {module: {key: value}}. Other types: the type's fields as {key: value}. A phone is \"+31201234567\"; money {\"amount\": \"19.99\", \"currency\": \"EUR\"}; an address {street, city, region, postal_code, country (two letters)}; a place {lat, lng, name, address}; opening hours {\"week\": {\"mon\": [[\"09:00\", \"17:00\"]]}, \"exceptions\": [{\"date\": \"2026-12-25\", \"hours\": []}]}."}},"required":["title","body"]}"#,
        effect: Effect::Write,
        permission: None,
        run: create,
    },
    Tool {
        name: "content_update",
        title: "Edit a page or post",
        description: "Changes a page or post. Send only what changes; the rest stays. Set status to publish or unpublish. If you can't publish, edits to a live page are sent to an editor for approval instead. Pass the `version` from content_get so a newer edit isn't overwritten.",
        input: r#"{"type":"object","properties":{"id":{"type":"integer"},"version":{"type":"string","description":"The version content_get returned."},"title":{"type":"string","maxLength":255},"slug":{"type":"string"},"body":{"type":"string"},"excerpt":{"type":["string","null"],"maxLength":500},"status":{"type":"string","enum":["draft","published"]},"published_at":{"type":["string","null"]},"seo_title":{"type":["string","null"],"maxLength":120},"seo_description":{"type":["string","null"],"maxLength":300},"noindex":{"type":"boolean"},"parent_id":{"type":["integer","null"]},"tags":{"type":"array","items":{"type":"string"},"maxItems":10},"fields":{"type":"object"}},"required":["id"]}"#,
        effect: Effect::Write,
        permission: None,
        run: update,
    },
    Tool {
        name: "content_trash",
        title: "Move a page or post to the trash",
        description: "Moves a page or post to the trash: it leaves the site and can be restored with trash_restore (or from Admin → Pages → Trash) for 30 days.",
        input: r#"{"type":"object","properties":{"id":{"type":"integer"}},"required":["id"]}"#,
        effect: Effect::Remove,
        permission: None,
        run: trash,
    },
];

#[derive(Deserialize)]
struct Filters {
    #[serde(rename = "type")]
    kind: Option<String>,
    status: Option<PageStatus>,
    search: Option<String>,
    limit: Option<u64>,
    offset: Option<u64>,
}

#[derive(Deserialize)]
struct Id {
    id: u64,
}

fn kind(key: Option<&str>) -> laravel::Result<&'static ContentType> {
    let key = key.unwrap_or(content_types::PAGE.key);
    content_types::find(key).ok_or_else(|| laravel::abort_with(422, format!("There's no content type \"{key}\".")))
}

async fn allowed(user: &User, kind: &ContentType, action: Action) -> laravel::Result<()> {
    laravel::abort_unless(kind.allows(user, action).await?, 403)
}

/// An item of this site, not in the trash.
async fn find(id: u64) -> laravel::Result<Page> {
    Page::on_site()
        .filter(Page::deleted_at.is_null())
        .find(id)
        .await?
        .ok_or_else(|| laravel::abort(404))
}

/// An item as lists show it: id, type, title, slug, status, whether it's live, its path and dates.
pub fn summary(page: &Page) -> Value {
    json!({
        "id": page.id,
        "type": page.content_type,
        "title": page.title,
        "slug": page.slug,
        "status": page.status,
        "live": page.is_live(),
        "path": page.url_in("", page.address()),
        "published_at": page.published_at,
        "updated_at": page.updated_at,
    })
}

fn list(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let filters: Filters = args(input)?;
        let kind = kind(filters.kind.as_deref())?;
        allowed(user, kind, Action::View).await?;

        let mut query = Page::on_site().filter(Page::content_type.eq(kind.key) & Page::deleted_at.is_null());
        if let Some(status) = filters.status {
            query = query.filter(Page::status.eq(status));
        }
        if let Some(search) = filters
            .search
            .as_deref()
            .map(str::trim)
            .filter(|search| !search.is_empty())
        {
            let pattern = format!("%{}%", escape_like(search));
            query = query.filter(Page::title.like(pattern.clone()) | Page::slug.like(pattern));
        }
        let total = query.clone().count().await?;
        let items: Vec<Value> = query
            .order_by(Page::updated_at.desc())
            .offset(filters.offset.unwrap_or(0))
            .limit(limit(filters.limit))
            .get()
            .await?
            .iter()
            .map(summary)
            .collect();

        Ok(json!({ "type": kind.key, "total": total, "items": items }))
    })
}

fn get(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let Id { id } = args(input)?;
        let page = find(id).await?;
        let kind = content_types::of(&page);
        allowed(user, kind, Action::View).await?;

        let fields = match kind.key == content_types::PAGE.key {
            true => Value::Object(page_fields::json(page.id).await?),
            false => json!(kind.values(&page)),
        };
        let translations: Vec<Value> = PageTranslation::query()
            .filter(PageTranslation::page_id.eq(page.id))
            .get()
            .await?
            .into_iter()
            .map(|translation| {
                json!({
                    "locale": translation.locale,
                    "title": translation.title,
                    "slug": translation.slug,
                    // Goes with content_translate, like the item's own `version`.
                    "version": translation.updated_at,
                    "fields": translation.fields,
                })
            })
            .collect();

        let mut item = summary(&page);
        let extra = json!({
            "version": page.updated_at,
            "excerpt": page.excerpt,
            "body": page.body,
            "seo_title": page.seo_title,
            "seo_description": page.seo_description,
            "seo_image_id": page.seo_image_id,
            "noindex": page.noindex,
            "parent_id": page.parent_id,
            "tags": page.tags().get().await?.into_iter().map(|tag| tag.name).collect::<Vec<_>>(),
            "fields": fields,
            "translations": translations,
            "pending_changes": PageChange::of(&page).await?.len(),
            "checks": content_checks::run(saved_draft(&page)).await?,
        });
        if let (Value::Object(item), Value::Object(extra)) = (&mut item, extra) {
            item.extend(extra);
        }
        Ok(item)
    })
}

fn create(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let mut input = object(input)?;
        let kind = kind(input.remove("type").as_ref().and_then(Value::as_str))?;
        if !input.contains_key("slug")
            && let Some(title) = input.get("title").and_then(Value::as_str)
        {
            input.insert("slug".to_owned(), json!(slugs::generate(title, kind.key).await?.0));
        }
        input.entry("status").or_insert(json!("draft"));

        let changes: Changes = args(Value::Object(input))?;
        let page = editing::create(user, kind, changes).await?;
        Ok(json!({ "created": summary(&page) }))
    })
}

fn update(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let (saved, page) = edit(user, input, false).await?;
        let result = match saved {
            Saved::Saved => "saved",
            Saved::Proposed => {
                "sent for approval (you can't publish, so an editor has to approve changes to a live page)"
            }
        };
        Ok(json!({ "result": result, "item": summary(&page) }))
    })
}

/// content_update's work, which the API shares: `input` holds the `id`, an optional `version` and
/// only what changes. With `review`, nothing is published or unpublished and changes to a live
/// page wait for a publisher (`editing::update_for_review`).
pub async fn edit(user: &User, input: Value, review: bool) -> laravel::Result<(Saved, Page)> {
    let mut input = object(input)?;
    let id = input
        .remove("id")
        .and_then(|id| id.as_u64())
        .ok_or_else(|| laravel::abort_with(422, "Say which item: `id`."))?;
    let version: Option<Timestamp> = match input.remove("version") {
        Some(version) => Some(args(version)?),
        None => None,
    };
    let mut page = find(id).await?;

    // Starts from what's saved, so only what the assistant sent changes.
    let mut current = json!({
        "title": page.title,
        "slug": page.slug,
        "excerpt": page.excerpt,
        "body": page.body,
        "status": page.status,
        "published_at": page.published_at,
        "seo_title": page.seo_title,
        "seo_description": page.seo_description,
        "seo_image_id": page.seo_image_id,
        "noindex": page.noindex,
        "parent_id": page.parent_id,
        "tags": page.tags().get().await?.into_iter().map(|tag| tag.name).collect::<Vec<_>>(),
    });
    let kind = content_types::of(&page);
    if kind.key != content_types::PAGE.key {
        let mut fields: Map<String, Value> = kind
            .values(&page)
            .into_iter()
            .map(|(key, value)| (key, json!(value)))
            .collect();
        if let Some(Value::Object(sent)) = input.remove("fields") {
            fields.extend(sent);
        }
        current["fields"] = Value::Object(fields);
    }
    if let Value::Object(current) = &mut current {
        current.extend(input);
    }

    let changes: Changes = args(current)?;
    let saved = match review {
        true => editing::update_for_review(user, &mut page, changes, version).await?,
        false => editing::update(user, &mut page, changes, version).await?,
    };
    Ok((saved, page))
}

fn trash(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let Id { id } = args(input)?;
        let mut page = find(id).await?;
        editing::trash(user, &mut page).await?;
        Ok(json!({ "trashed": summary(&page) }))
    })
}

fn object(input: Value) -> laravel::Result<Map<String, Value>> {
    match input {
        Value::Object(map) => Ok(map),
        _ => Err(laravel::abort_with(422, "The arguments must be an object.")),
    }
}
