//! The editorial workflow around an item: its translations, its history (revisions and the trash)
//! and changes waiting for approval. Each tool goes through the code the admin screens use
//! (`support::translating`, `support::editing`, `support::reviewing`).

use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::models::{Page, PageChange, PagePolicy, PageRevision, PageTranslation};
use crate::support::content_types::{self, Action};
use crate::support::editing::{self, Saved};
use crate::support::reviewing::{self, Dropped};
use crate::support::translating::{self, Translation};
use cms_kernel::models::User;
use cms_kernel::tools::{Effect, Tool, ToolFuture, args, limit};

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "content_translate",
        title: "Translate a page or post",
        description: "Creates or replaces a page's or post's translation into one of the site's languages (site_overview lists them). Send the whole translation: title, slug, Markdown body, and optionally the excerpt and the type's text fields in that language (other fields are shared by every language). Pass the translation's `version` from content_get when replacing one. If you can't publish, a translation of a live page waits for an editor's approval.",
        input: r#"{"type":"object","properties":{"id":{"type":"integer"},"locale":{"type":"string","description":"A language code the site supports, not the original language."},"title":{"type":"string","maxLength":255},"slug":{"type":"string","description":"lowercase letters, digits and single dashes, unique per language"},"excerpt":{"type":"string","maxLength":500},"body":{"type":"string","description":"Markdown"},"fields":{"type":"object","description":"The type's text, long-text and Markdown fields in this language, {key: value}, and its groups that hold any: send a group's whole list of entries."},"version":{"type":"string","description":"The translation's version from content_get; leave out for a new translation."}},"required":["id","locale","title","slug","body"]}"#,
        effect: Effect::Write,
        permission: None,
        run: translate,
    },
    Tool {
        name: "content_revisions",
        title: "List a page's earlier versions",
        description: "Lists the saved earlier versions of a page or post (the original, or one translation), newest first: when, by whom, and their title. content_restore puts one back.",
        input: r#"{"type":"object","properties":{"id":{"type":"integer"},"locale":{"type":"string","description":"A translation's language; leave out for the original."},"limit":{"type":"integer","minimum":1,"maximum":50}},"required":["id"]}"#,
        effect: Effect::Read,
        permission: None,
        run: revisions,
    },
    Tool {
        name: "content_restore",
        title: "Restore an earlier version",
        description: "Puts an earlier version (from content_revisions) of a page or post back: its text and fields. The current version is kept as a revision first, so this can be undone, and whether it's published doesn't change. If you can't publish, restoring a live page waits for approval.",
        input: r#"{"type":"object","properties":{"id":{"type":"integer"},"revision_id":{"type":"integer"}},"required":["id","revision_id"]}"#,
        effect: Effect::Write,
        permission: None,
        run: restore,
    },
    Tool {
        name: "changes_list",
        title: "List changes waiting for approval",
        description: "Lists edits to live pages that wait for an editor's approval, oldest first. Publishers see everyone's; others see their own. Read one with changes_get; approve or reject it with changes_review.",
        input: r#"{"type":"object","properties":{"limit":{"type":"integer","minimum":1,"maximum":100}}}"#,
        effect: Effect::Read,
        permission: None,
        run: changes_list,
    },
    Tool {
        name: "changes_get",
        title: "Read changes waiting for approval",
        description: "Returns one set of waiting changes next to what's live now: title, slug, excerpt and Markdown body of each, so you can review what would change.",
        input: r#"{"type":"object","properties":{"id":{"type":"integer"}},"required":["id"]}"#,
        effect: Effect::Read,
        permission: None,
        run: changes_get,
    },
    Tool {
        name: "changes_review",
        title: "Approve or reject waiting changes",
        description: "Approve puts waiting changes live (publishers only); reject turns them down and tells their author. An author can withdraw their own changes with reject.",
        input: r#"{"type":"object","properties":{"id":{"type":"integer"},"decision":{"type":"string","enum":["approve","reject"]}},"required":["id","decision"]}"#,
        effect: Effect::Write,
        permission: None,
        run: changes_review,
    },
    Tool {
        name: "trash_list",
        title: "List the trash",
        description: "Lists pages and posts in this site's trash, most recently trashed first. They're deleted for good after 30 days; trash_restore brings one back.",
        input: r#"{"type":"object","properties":{"limit":{"type":"integer","minimum":1,"maximum":100}}}"#,
        effect: Effect::Read,
        permission: None,
        run: trash_list,
    },
    Tool {
        name: "trash_restore",
        title: "Restore from the trash",
        description: "Takes a page or post out of the trash, with the status it had.",
        input: r#"{"type":"object","properties":{"id":{"type":"integer"}},"required":["id"]}"#,
        effect: Effect::Write,
        permission: None,
        run: trash_restore,
    },
];

#[derive(Deserialize)]
struct TranslateArgs {
    id: u64,
    locale: String,
    #[serde(flatten)]
    translation: Translation,
    version: Option<Timestamp>,
}

#[derive(Deserialize)]
struct RevisionArgs {
    id: u64,
    #[serde(default)]
    locale: String,
    limit: Option<u64>,
}

#[derive(Deserialize)]
struct RestoreArgs {
    id: u64,
    revision_id: u64,
}

#[derive(Deserialize)]
struct Id {
    id: u64,
}

#[derive(Deserialize)]
struct Limit {
    limit: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Decision {
    Approve,
    Reject,
}

#[derive(Deserialize)]
struct ReviewArgs {
    id: u64,
    decision: Decision,
}

/// An item of this site, not in the trash, that `user` may see.
async fn item(user: &User, id: u64) -> laravel::Result<Page> {
    let page = Page::on_site()
        .filter(Page::deleted_at.is_null())
        .find(id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    laravel::abort_unless(content_types::of(&page).allows(user, Action::View).await?, 403)?;
    Ok(page)
}

fn outcome(saved: Saved, done: &str) -> &str {
    match saved {
        Saved::Saved => done,
        Saved::Proposed => "sent for approval (you can't publish, so an editor has to approve changes to a live page)",
    }
}

fn translate(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let TranslateArgs {
            id,
            locale,
            translation,
            version,
        } = args(input)?;
        let saved = translate_item(user, id, &locale, translation, version, false).await?;
        Ok(json!({ "result": outcome(saved, "saved"), "id": id, "locale": locale.to_lowercase() }))
    })
}

/// content_translate's work, which the API shares. Without `version` the translation must be new.
/// With `review`, a translation of a live page waits for a publisher
/// (`translating::save_for_review`).
pub async fn translate_item(
    user: &User,
    id: u64,
    locale: &str,
    translation: Translation,
    version: Option<Timestamp>,
    review: bool,
) -> laravel::Result<Saved> {
    let page = item(user, id).await?;
    let new = version.is_none();
    match review {
        true => translating::save_for_review(user, &page, locale, translation, version, new).await,
        false => translating::save(user, &page, locale, translation, version, new).await,
    }
}

fn revisions(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let RevisionArgs {
            id,
            locale,
            limit: wanted,
        } = args(input)?;
        let page = item(user, id).await?;
        let mut revisions = Vec::new();
        for revision in PageRevision::latest(page.id, &locale.to_lowercase(), limit(wanted).min(50)).await? {
            let by = match revision.user_id {
                Some(id) => User::find(id).await?.map(|author| author.name),
                None => None,
            };
            revisions.push(json!({
                "revision_id": revision.id,
                "locale": revision.locale,
                "saved_at": revision.created_at,
                "replaced_by": by,
                "title": revision.title,
                "slug": revision.slug,
                "status": revision.status,
                "keeps_fields": revision.fields.is_some(),
            }));
        }
        Ok(json!({ "id": page.id, "revisions": revisions }))
    })
}

fn restore(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let RestoreArgs { id, revision_id } = args(input)?;
        let mut page = item(user, id).await?;
        let revision = PageRevision::find(revision_id)
            .await?
            .ok_or_else(|| laravel::abort(404))?;
        let saved = editing::restore_revision(user, &mut page, &revision).await?;
        Ok(json!({ "result": outcome(saved, "restored"), "id": page.id, "title": page.title }))
    })
}

/// A waiting change of this site that `user` may see: a publisher any, others their own.
async fn change(user: &User, id: u64) -> laravel::Result<(PageChange, Page)> {
    let change = PageChange::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let page = Page::on_site()
        .find(change.page_id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    let mine = change.user_id == Some(user.id);
    laravel::abort_unless(mine || user.can(PagePolicy::publish, ()).await?, 403)?;
    laravel::abort_unless(user.can(PagePolicy::update, &page).await?, 403)?;
    Ok((change, page))
}

fn changes_list(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let Limit { limit: wanted } = args(input)?;
        let publisher = user.can(PagePolicy::publish, ()).await?;
        let mut query = PageChange::query().order_by(PageChange::updated_at);
        if !publisher {
            query = query.filter(PageChange::user_id.eq(user.id));
        }

        let mut changes = Vec::new();
        for change in query.get().await? {
            let Some(page) = Page::on_site().find(change.page_id).await? else {
                continue;
            };
            if !user.can(PagePolicy::update, &page).await? {
                continue;
            }
            let author = match change.user_id {
                Some(id) => User::find(id).await?.map(|author| author.name),
                None => None,
            };
            changes.push(json!({
                "id": change.id,
                "page": { "id": page.id, "type": page.content_type, "title": page.title },
                "locale": change.locale,
                "author": author,
                "proposed_title": change.title,
                "updated_at": change.updated_at,
            }));
            if changes.len() as u64 >= limit(wanted) {
                break;
            }
        }
        Ok(json!({ "changes": changes }))
    })
}

fn changes_get(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let Id { id } = args(input)?;
        let (change, page) = change(user, id).await?;
        let live = match change.locale.is_empty() {
            true => Some(json!({ "title": page.title, "slug": page.slug, "excerpt": page.excerpt, "body": page.body })),
            false => PageTranslation::query()
                .filter(PageTranslation::page_id.eq(page.id) & PageTranslation::locale.eq(&change.locale))
                .first()
                .await?
                .map(|translation| {
                    json!({
                        "title": translation.title,
                        "slug": translation.slug,
                        "excerpt": translation.excerpt,
                        "body": translation.body,
                        "fields": translation.fields,
                    })
                }),
        };
        Ok(json!({
            "id": change.id,
            "page_id": page.id,
            "locale": change.locale,
            "proposed": {
                "title": change.title,
                "slug": change.slug,
                "excerpt": change.excerpt,
                "body": change.body,
                "fields": change.fields,
                "module_fields": change.module_fields,
            },
            "live": live,
        }))
    })
}

fn changes_review(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let ReviewArgs { id, decision } = args(input)?;
        let (change, _) = change(user, id).await?;
        let result = match decision {
            Decision::Approve => {
                let page = reviewing::approve(user, change).await?;
                json!({ "result": "approved and published", "page_id": page.id })
            }
            Decision::Reject => {
                let (page, dropped) = reviewing::drop(user, change).await?;
                let result = match dropped {
                    Dropped::Withdrawn => "withdrawn",
                    Dropped::Rejected => "rejected; the author was told",
                };
                json!({ "result": result, "page_id": page.id })
            }
        };
        Ok(result)
    })
}

fn trash_list(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let Limit { limit: wanted } = args(input)?;
        let mut items = Vec::new();
        for page in Page::on_site()
            .filter(Page::deleted_at.is_not_null())
            .order_by(Page::deleted_at.desc())
            .get()
            .await?
        {
            if !content_types::of(&page).allows(user, Action::View).await? {
                continue;
            }
            items.push(json!({
                "id": page.id,
                "type": page.content_type,
                "title": page.title,
                "slug": page.slug,
                "status": page.status,
                "trashed_at": page.deleted_at,
            }));
            if items.len() as u64 >= limit(wanted) {
                break;
            }
        }
        Ok(json!({ "items": items }))
    })
}

fn trash_restore(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let Id { id } = args(input)?;
        let mut page = Page::on_site()
            .filter(Page::deleted_at.is_not_null())
            .find(id)
            .await?
            .ok_or_else(|| laravel::abort(404))?;
        editing::untrash(user, &mut page).await?;
        Ok(
            json!({ "restored": { "id": page.id, "type": page.content_type, "title": page.title, "status": page.status } }),
        )
    })
}
