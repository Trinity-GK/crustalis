//! Saving pages and items of other content types: permissions, publishing rules, fields, locks,
//! approvals, revisions, the audit log and the content cache, in one place. The admin screens call
//! it after checking their forms, and so do the AI tools (`crate::tools`), so an edit made either
//! way is held to the same rules.

use std::collections::BTreeMap;

use laravel::model::{Fill, create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{Validate, invalid};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::events::PageSaved;
use crate::models::{Page, PageChange, PageLock, PagePolicy, PageRevision, PageStatus, Proposal, User};
use crate::modules::page_fields;
use crate::support::audit::Entry;
use crate::support::content_checks::{self, Draft};
use crate::support::content_types::{self, Action, ContentType, PAGE};
use crate::support::{content_cache, page_paths, seo, tags};

/// What a save sets. The admin forms build it from their checked input; the AI tools from what
/// the model sent, checked here with the same rules.
#[derive(Debug, Clone, Deserialize, Validate, Fill)]
#[fills(Page)]
pub struct Changes {
    #[validate(required, max_length(255))]
    pub title: String,
    #[validate(bail, required, max_length(255), regex(r"\A[a-z0-9]+(?:-[a-z0-9]+)*\z").message("The slug may only contain lowercase letters, numbers and single dashes."))]
    pub slug: String,
    #[validate(max_length(500))]
    pub excerpt: Option<String>,
    #[validate(required, max_length(100000))]
    pub body: String,
    pub status: PageStatus,
    /// When a published item goes live; empty means now. A later time schedules it.
    pub published_at: Option<Timestamp>,
    #[validate(max_length(120))]
    pub seo_title: Option<String>,
    #[validate(max_length(300))]
    pub seo_description: Option<String>,
    pub seo_image_id: Option<u64>,
    #[serde(default)]
    pub noindex: bool,
    /// Pages only: the page this one sits under.
    pub parent_id: Option<u64>,
    #[fill(skip)]
    #[serde(default)]
    #[validate(max_items(10), each(max_length(40)))]
    pub tags: Vec<String>,
    /// Pages: module page fields, `{ module: { key: value } }`. Other types: their schema's
    /// fields, `{ key: "value" }`.
    #[fill(skip)]
    #[serde(default)]
    pub fields: Map<String, Value>,
}

/// What became of an update.
pub enum Saved {
    Saved,
    /// A live page edited by someone who can't publish: the edits wait for a publisher.
    Proposed,
}

impl Changes {
    fn draft(&self) -> Draft {
        Draft {
            title: self.title.clone(),
            body: self.body.clone(),
            excerpt: self.excerpt.clone(),
            seo_title: self.seo_title.clone(),
            seo_description: self.seo_description.clone(),
            has_share_image: self.seo_image_id.is_some(),
            has_generated_card: crate::support::seo::draws_share_cards(),
        }
    }

    /// The fields as the content type's schema takes them (other types than pages).
    fn type_fields(&self) -> BTreeMap<String, Option<String>> {
        self.fields
            .iter()
            .map(|(key, value)| {
                let text = match value {
                    Value::Null => None,
                    Value::String(text) => Some(text.clone()),
                    other => Some(other.to_string()),
                };
                (key.clone(), text)
            })
            .collect()
    }

    /// What every save checks before it writes, for a new item (`page` is `None`) or an existing one.
    async fn check(&mut self, kind: &ContentType, page: Option<&Page>) -> laravel::Result<()> {
        self.slug = self.slug.trim().to_lowercase();
        self.validate().await?;

        let taken = Page::on_site()
            .filter(Page::slug.eq(self.slug.as_str()))
            .filter(Page::id.ne(page.map_or(0, |page| page.id)))
            .exists()
            .await?;
        if taken {
            invalid!(slug => "The slug has already been taken.");
        }

        if kind.key == PAGE.key {
            if let Some(parent) = self.parent_id
                && !page_paths::may_nest(page.map(|page| page.id), parent).await?
            {
                invalid!(parent_id => "A page can't sit under itself, a page below it, or more than 8 levels deep.");
            }
        } else {
            self.parent_id = None;
        }

        seo::check_share_image(self.seo_image_id).await?;
        if self.status == PageStatus::Published {
            content_checks::guard_publishing(self.draft()).await?;
        }
        Ok(())
    }
}

/// Creates an item of `kind` as `user`, who must be allowed to create (and, to publish it,
/// publish) that type.
pub async fn create(user: &User, kind: &'static ContentType, mut changes: Changes) -> laravel::Result<Page> {
    laravel::abort_unless(kind.allows(user, Action::Create).await?, 403)?;
    if changes.status == PageStatus::Published && !kind.allows(user, Action::Publish).await? {
        match kind.key == PAGE.key {
            true => invalid!(status => "Your role can't publish pages. Save it as a draft for an editor to publish."),
            false => invalid!(status => "Your role can't publish this. Save it as a draft for an editor to publish."),
        }
    }
    changes.check(kind, None).await?;

    let (module_fields, type_fields) = fields(kind, &changes)?;
    let published_at = match changes.status {
        PageStatus::Published => Some(changes.published_at.unwrap_or_else(|| laravel::now().timestamp())),
        PageStatus::Draft => None,
    };

    let page = create!(Page {
        author_id: user.id,
        content_type: kind.key,
        fields: type_fields,
        published_at,
        ..&changes
    })
    .await?;
    page.tags().sync(tags::ids_for(&changes.tags).await?).await?;
    if let Some(module_fields) = module_fields {
        page_fields::save(page.id, &module_fields).await?;
    }
    content_cache::changed().await?;

    let (event, noun) = names(kind, "created");
    Entry::new(event, format!("Created {noun} “{}”", page.title))
        .by(user.id)
        .on(kind.key, page.id)
        .with(json!({ "status": page.status }))
        .record()
        .await;

    Ok(page)
}

/// Saves `changes` to `page` as `user`. `version` is the `updated_at` the editor started from; a
/// save over a newer version is refused, as is one while someone else holds the page's lock.
pub async fn update(
    user: &User,
    page: &mut Page,
    mut changes: Changes,
    version: Option<Timestamp>,
) -> laravel::Result<Saved> {
    user.authorize(PagePolicy::update, &*page).await?;
    let kind = content_types::of(page);
    let can_publish = kind.allows(user, Action::Publish).await?;

    if kind.key == PAGE.key {
        if changes.status != page.status && !can_publish {
            invalid!(status => "Your role can't publish or unpublish pages.");
        }
    } else if !can_publish && (changes.status != page.status || page.is_published()) {
        // Pages send such edits for approval; other types don't have that workflow yet, so
        // someone who can't publish can't change what's live either.
        invalid!(status => "Your role can't change published items or publish them.");
    }

    changes.check(kind, Some(page)).await?;
    let (module_fields, type_fields) = fields(kind, &changes)?;
    PageLock::check_save(page, user, version).await?;

    // Proposed changes cover the title, slug, excerpt and body; module fields wait for a publisher.
    if kind.key == PAGE.key && user.can(PagePolicy::edits_need_approval, &*page).await? {
        propose(user, page, &changes).await?;
        return Ok(Saved::Proposed);
    }

    let published_at = match changes.status {
        PageStatus::Published => Some(
            changes
                .published_at
                .or(page.published_at)
                .unwrap_or_else(|| laravel::now().timestamp()),
        ),
        PageStatus::Draft => None,
    };

    PageRevision::snapshot(page, Some(user.id)).await?;

    let was = page.status;
    match kind.key == PAGE.key {
        true => {
            update!(page {
                published_at,
                ..&changes
            })
            .await?
        }
        false => {
            update!(page {
                fields: type_fields,
                published_at,
                ..&changes
            })
            .await?
        }
    };
    page.tags().sync(tags::ids_for(&changes.tags).await?).await?;
    if let Some(module_fields) = module_fields {
        page_fields::save(page.id, &module_fields).await?;
    }
    content_cache::changed().await?;

    let verb = match (was, page.status) {
        (PageStatus::Draft, PageStatus::Published) => "published",
        (PageStatus::Published, PageStatus::Draft) => "unpublished",
        _ => "updated",
    };
    let (event, noun) = names(kind, verb);
    Entry::new(event, format!("Saved {noun} “{}”", page.title))
        .by(user.id)
        .on(kind.key, page.id)
        .record()
        .await;

    if kind.key == PAGE.key {
        announce(page, user, false).await;
    }
    Ok(Saved::Saved)
}

/// Moves `page` to the trash as `user`. It disappears from the site and can be restored for 30 days.
pub async fn trash(user: &User, page: &mut Page) -> laravel::Result<()> {
    laravel::abort_if(page.is_trashed(), 404)?;
    laravel::abort_unless(user.can(PagePolicy::delete, &*page).await?, 403)?;
    let kind = content_types::of(page);

    update!(page {
        deleted_at: laravel::now()
    })
    .await?;
    content_cache::changed().await?;

    let (event, noun) = names(kind, "trashed");
    Entry::new(event, format!("Moved {noun} “{}” to the trash", page.title))
        .by(user.id)
        .on(kind.key, page.id)
        .record()
        .await;
    Ok(())
}

/// The fields checked against what they belong to: module page fields for pages, the type's
/// schema (stored as JSON in `pages.fields`) for the others.
type CheckedFields = (Option<page_fields::Accepted>, Option<String>);

fn fields(kind: &ContentType, changes: &Changes) -> laravel::Result<CheckedFields> {
    Ok(match kind.key == PAGE.key {
        true => (Some(page_fields::accept(&changes.fields)?), None),
        false => (None, kind.check(&changes.type_fields())?),
    })
}

/// The audit event and the noun for its description: `page.created`/“page”, or
/// `entry.created`/“post” for the other types.
fn names(kind: &ContentType, verb: &str) -> (&'static str, String) {
    let event = match (kind.key == PAGE.key, verb) {
        (true, "created") => "page.created",
        (true, "published") => "page.published",
        (true, "unpublished") => "page.unpublished",
        (true, "trashed") => "page.trashed",
        (true, _) => "page.updated",
        (false, "created") => "entry.created",
        (false, "published") => "entry.published",
        (false, "unpublished") => "entry.unpublished",
        (false, "trashed") => "entry.trashed",
        (false, _) => "entry.updated",
    };
    (event, kind.singular.to_lowercase())
}

async fn propose(user: &User, page: &Page, changes: &Changes) -> laravel::Result<()> {
    PageChange::propose(
        page,
        "",
        user.id,
        Proposal {
            title: &changes.title,
            slug: &changes.slug,
            excerpt: changes.excerpt.clone(),
            body: &changes.body,
        },
    )
    .await?;

    Entry::new(
        "page.changes_proposed",
        format!("Sent changes to “{}” for approval", page.title),
    )
    .by(user.id)
    .on("page", page.id)
    .record()
    .await;

    announce(page, user, true).await;
    Ok(())
}

/// Tells everyone else with this page's editor open that it changed under them. The tab that saved
/// already shows the result, so it's left out.
async fn announce(page: &Page, user: &User, proposed: bool) {
    let saved = PageSaved {
        page_id: page.id,
        by: user.name.clone(),
        proposed,
    };

    if let Err(error) = laravel::broadcast::event(saved).to_others().await {
        laravel::report(error);
    }
}
