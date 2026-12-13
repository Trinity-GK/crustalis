//! Saving pages and items of other content types: permissions, publishing rules, fields, locks,
//! approvals, revisions, the audit log and the content cache, in one place. The admin screens call
//! it after checking their forms, and so do the AI tools (`cms_kernel::tools`), so an edit made either
//! way is held to the same rules.

use laravel::model::{Fill, create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{Validate, invalid};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use cms_kernel::events::PageSaved;
use cms_kernel::models::{
    Page, PageChange, PageLock, PagePolicy, PageRevision, PageStatus, PageTranslation, Proposal, TranslationText, User,
};
use cms_kernel::pages::fields as page_fields;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::content_checks::{self, Draft};
use cms_kernel::support::content_types::{self, Action, ContentType, PAGE};
use cms_kernel::support::tags;
use cms_kernel::support::{content_cache, seo};

use crate::support::page_paths;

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
    /// fields, `{ key: value }`.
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
            has_generated_card: cms_kernel::support::seo::draws_share_cards(),
        }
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

    let (module_fields, type_fields) = fields(kind, &changes, None).await?;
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
    changes: Changes,
    version: Option<Timestamp>,
) -> laravel::Result<Saved> {
    save(user, page, changes, version, false).await
}

/// Like [`update`], for changes made on `user`'s behalf by something else (a plugin): it never
/// publishes or unpublishes, and changes to a live page always wait for a publisher, even when
/// `user` could publish them. Live items of other types, which have no approvals, can't be changed.
pub async fn update_for_review(
    user: &User,
    page: &mut Page,
    changes: Changes,
    version: Option<Timestamp>,
) -> laravel::Result<Saved> {
    save(user, page, changes, version, true).await
}

async fn save(
    user: &User,
    page: &mut Page,
    mut changes: Changes,
    version: Option<Timestamp>,
    review: bool,
) -> laravel::Result<Saved> {
    user.authorize(PagePolicy::update, &*page).await?;
    let kind = content_types::of(page);
    let can_publish = kind.allows(user, Action::Publish).await?;

    if review {
        if changes.status != page.status {
            invalid!(status => "This can't publish or unpublish: do that in the editor.");
        }
        if kind.key != PAGE.key && page.is_published() {
            invalid!(status => "Live posts and entries can only be changed in the editor.");
        }
    }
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
    let (module_fields, type_fields) = fields(kind, &changes, Some(page.id)).await?;
    PageLock::check_save(page, user, version).await?;

    // Proposed changes, module fields included, wait for a publisher.
    if kind.key == PAGE.key
        && ((review && page.is_published()) || user.can(PagePolicy::edits_need_approval, &*page).await?)
    {
        propose(user, page, &changes, module_fields.as_ref()).await?;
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

/// Puts `revision` of `page` (of the original, or of one translation) back as `user`. The current
/// version is kept as a revision first, so a restore can be undone; publication doesn't change. A
/// slug taken since stays as it is. Through approval when `user`'s edits to the live page need it.
pub async fn restore_revision(user: &User, page: &mut Page, revision: &PageRevision) -> laravel::Result<Saved> {
    user.authorize(PagePolicy::update, &*page).await?;
    laravel::abort_unless(revision.page_id == page.id, 404)?;
    refuse_unapprovable(user, page).await?;
    if !revision.locale.is_empty() {
        return restore_translation(user, page, revision).await;
    }

    let slug_taken = Page::on_site()
        .filter(Page::slug.eq(&revision.slug) & Page::id.ne(page.id))
        .exists()
        .await?;
    let slug = match slug_taken {
        true => page.slug.clone(),
        false => revision.slug.clone(),
    };

    if user.can(PagePolicy::edits_need_approval, &*page).await? {
        PageChange::propose(
            page,
            "",
            user.id,
            Proposal {
                title: &revision.title,
                slug: &slug,
                excerpt: revision.excerpt.clone(),
                body: &revision.body,
                fields: None,
                module_fields: revision.module_fields.clone(),
            },
        )
        .await?;
        return Ok(Saved::Proposed);
    }

    PageRevision::snapshot(page, Some(user.id)).await?;
    update!(page {
        title: &revision.title,
        slug,
        excerpt: revision.excerpt.clone(),
        body: &revision.body,
    })
    .await?;
    // Revisions from before fields were kept have none to bring back.
    if let Some(fields) = &revision.fields {
        update!(page {
            fields: (fields != "{}").then(|| fields.clone()),
        })
        .await?;
    }
    if let Some(module_fields) = &revision.module_fields {
        page_fields::restore(page.id, module_fields, true).await?;
    }

    Entry::new(
        "page.restored_revision",
        format!("Restored an earlier version of “{}”", page.title),
    )
    .by(user.id)
    .on("page", page.id)
    .with(json!({ "revision": revision.id }))
    .record()
    .await;

    Ok(Saved::Saved)
}

async fn restore_translation(user: &User, page: &Page, revision: &PageRevision) -> laravel::Result<Saved> {
    let locale = revision.locale.clone();
    let slug_taken = PageTranslation::query()
        .filter(
            PageTranslation::site_id.eq(page.site_id)
                & PageTranslation::locale.eq(&locale)
                & PageTranslation::slug.eq(&revision.slug)
                & PageTranslation::page_id.ne(page.id),
        )
        .exists()
        .await?;
    let current = PageTranslation::query()
        .filter(PageTranslation::page_id.eq(page.id) & PageTranslation::locale.eq(&locale))
        .first()
        .await?;
    let slug = match (slug_taken, &current) {
        (true, Some(current)) => current.slug.clone(),
        (true, None) => page.slug.clone(),
        (false, _) => revision.slug.clone(),
    };

    if user.can(PagePolicy::edits_need_approval, page).await? {
        PageChange::propose(
            page,
            &locale,
            user.id,
            Proposal {
                title: &revision.title,
                slug: &slug,
                excerpt: revision.excerpt.clone(),
                body: &revision.body,
                fields: revision.fields.clone(),
                module_fields: None,
            },
        )
        .await?;
        return Ok(Saved::Proposed);
    }

    let fields = match &revision.fields {
        Some(fields) => (fields != "{}").then(|| fields.clone()),
        None => current.and_then(|translation| translation.fields),
    };
    PageTranslation::save(
        page,
        &locale,
        TranslationText {
            title: &revision.title,
            slug: &slug,
            excerpt: revision.excerpt.clone(),
            body: &revision.body,
            fields,
        },
        Some(user.id),
    )
    .await?;

    Entry::new(
        "page.restored_revision",
        format!("Restored an earlier version of “{}”", page.title),
    )
    .by(user.id)
    .on("page", page.id)
    .with(json!({ "revision": revision.id, "locale": locale }))
    .record()
    .await;

    Ok(Saved::Saved)
}

/// Takes `page` out of the trash as `user`, who must be allowed to delete its type.
pub async fn untrash(user: &User, page: &mut Page) -> laravel::Result<()> {
    user.authorize(PagePolicy::delete, &*page).await?;
    laravel::abort_unless(page.is_trashed(), 404)?;

    update!(page {
        deleted_at: None::<Timestamp>
    })
    .await?;

    Entry::new(
        "page.restored",
        format!("Restored page “{}” from the trash", page.title),
    )
    .by(user.id)
    .on("page", page.id)
    .record()
    .await;

    Ok(())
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

async fn fields(kind: &ContentType, changes: &Changes, own_id: Option<u64>) -> laravel::Result<CheckedFields> {
    Ok(match kind.key == PAGE.key {
        true => (Some(page_fields::accept(&changes.fields)?), None),
        false => (None, kind.check(&changes.fields, own_id).await?),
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

async fn propose(
    user: &User,
    page: &Page,
    changes: &Changes,
    module_fields: Option<&page_fields::Accepted>,
) -> laravel::Result<()> {
    PageChange::propose(
        page,
        "",
        user.id,
        Proposal {
            title: &changes.title,
            slug: &changes.slug,
            excerpt: changes.excerpt.clone(),
            body: &changes.body,
            fields: None,
            module_fields: module_fields
                .filter(|fields| !fields.is_empty())
                .map(page_fields::encode),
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

/// Edits to a live item of another type by someone who can't publish it are refused: only pages
/// have the approval workflow so far (see [`update`]).
pub async fn refuse_unapprovable(user: &User, page: &Page) -> laravel::Result<()> {
    let needs_approval = user
        .can(cms_kernel::models::PagePolicy::edits_need_approval, page)
        .await?;
    laravel::abort_if(
        needs_approval
            && cms_kernel::support::content_types::of(page).key != cms_kernel::support::content_types::PAGE.key,
        403,
    )
}

/// Whether `user` writes content, the condition for the editor's helpers (previews, block types).
pub async fn may_write_pages(user: &User) -> laravel::Result<bool> {
    Ok(user.can_do(cms_kernel::models::Permission::PagesEdit).await?
        || user.can_do(cms_kernel::models::Permission::PagesCreate).await?)
}
