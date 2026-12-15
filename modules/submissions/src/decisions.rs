//! What staff decide about an entry (SUBMIT-6, SUBMIT-7): approve it, or send it back with a reason,
//! which takes it off the site if it's live. Shared by Admin → Submissions, reports and the AI tools.

use laravel::db;
use laravel::model::update;
use laravel::validation::invalid;
use sha2::{Digest, Sha256};

use cms_kernel::models::User;
use cms_kernel::notices::{self, Audience, Notice};
use cms_kernel::support::audit::Entry;
use cms_kernel::support::sites;
use cms_module_pages::models::{Page as Item, PageStatus};
use cms_module_pages::support::content_types::{self, Action};
use cms_module_pages::support::editing::{self, Changes};

use crate::DECIDED_NOTICE;
use crate::models::{State, Submission};

/// What an entry says now, as a short fingerprint: staff approve the [`version`] they looked at, and
/// one its member changed since is refused, so what goes live is what was reviewed.
pub fn version(item: &Item) -> String {
    let digest = Sha256::new()
        .chain_update(&item.title)
        .chain_update([0])
        .chain_update(item.excerpt.as_deref().unwrap_or_default())
        .chain_update([0])
        .chain_update(&item.body)
        .chain_update([0])
        .chain_update(item.fields.as_deref().unwrap_or_default())
        .finalize();

    digest.iter().take(12).map(|byte| format!("{byte:02x}")).collect()
}

/// Puts a waiting entry live through the pages module's own save, as `staff`, who must be allowed
/// to publish its type: its checks, revision and audit entry apply as in the editor. `seen` is the
/// [`version`] staff reviewed.
pub async fn approve(staff: &User, submission: Submission, seen: &str) -> laravel::Result<()> {
    let (submission, item) = db::transaction_with_attempts(3, async |_| {
        let (mut submission, mut item) = locked(&submission).await?;
        if submission.state != State::Waiting {
            invalid!(decision => "Only entries waiting for review can be approved.");
        }
        if version(&item) != seen {
            invalid!(decision => "Its member changed this entry since you opened it: look at it again before you approve it.");
        }
        let kind = content_types::of(&item);
        laravel::abort_unless(kind.allows(staff, Action::Publish).await?, 403)?;

        let changes = Changes {
            title: item.title.clone(),
            slug: item.slug.clone(),
            excerpt: item.excerpt.clone(),
            body: item.body.clone(),
            status: PageStatus::Published,
            published_at: None,
            seo_title: item.seo_title.clone(),
            seo_description: item.seo_description.clone(),
            seo_image_id: item.seo_image_id,
            noindex: item.noindex,
            parent_id: None,
            tags: item.tags().get().await?.into_iter().map(|tag| tag.name).collect(),
            fields: kind.values(&item).into_iter().collect(),
        };
        editing::update(staff, &mut item, changes, None).await?;

        update!(submission {
            state: State::Live,
            reason: None::<String>,
            decided_at: laravel::now(),
            decided_by: Some(staff.id),
        })
        .await?;
        Ok((submission, item))
    })
    .await?;

    Entry::new("submission.approved", format!("Approved the entry “{}”", item.title))
        .by(staff.id)
        .on("submission", submission.id)
        .record()
        .await;
    notices::send(
        Notice::new(
            DECIDED_NOTICE,
            Audience::User(submission.user_id),
            "Your entry “:title” was approved and is live.",
        )
        .with("title", item.title.clone())
        .link(format!(
            "{}{}",
            sites::url_of(item.site_id).await?,
            item.url_in("", item.address())
        )),
    )
    .await;
    Ok(())
}

/// Sends an entry back to its member with `reason`, taking it off the site if it's live. Its member
/// can change it and send it again, and it waits for review then (SUBMIT-7).
pub async fn send_back(staff: &User, submission: Submission, reason: &str) -> laravel::Result<()> {
    let reason = reason.trim();
    let (submission, item, was_live) = db::transaction_with_attempts(3, async |_| {
        let (mut submission, mut item) = locked(&submission).await?;
        if !matches!(submission.state, State::Waiting | State::Live) {
            invalid!(decision => "Only entries waiting for review or live can be sent back.");
        }
        if reason.is_empty() {
            invalid!(reason => "Say why, so its member knows what to change.");
        }
        let was_live = submission.state == State::Live;
        if item.is_published() {
            update!(item {
                status: PageStatus::Draft,
                published_at: None::<laravel::time::Timestamp>,
            })
            .await?;
        }

        update!(submission {
            state: State::Returned,
            reason: Some(reason.to_owned()),
            decided_at: laravel::now(),
            decided_by: Some(staff.id),
        })
        .await?;
        Ok((submission, item, was_live))
    })
    .await?;
    let (event, description) = match was_live {
        true => ("submission.taken_down", format!("Took down the entry “{}”", item.title)),
        false => ("submission.returned", format!("Sent back the entry “{}”", item.title)),
    };
    Entry::new(event, description)
        .by(staff.id)
        .on("submission", submission.id)
        .with(serde_json::json!({ "reason": reason }))
        .record()
        .await;
    let message = match was_live {
        true => "Staff took your entry “:title” off the site: :reason",
        false => "Staff sent back your entry “:title”: :reason",
    };
    notices::send(
        Notice::new(DECIDED_NOTICE, Audience::User(submission.user_id), message)
            .with("title", item.title.clone())
            .with("reason", reason.to_owned())
            .link(format!(
                "{}/submissions/{}/edit",
                sites::url_of(item.site_id).await?,
                submission.id
            )),
    )
    .await;
    Ok(())
}

/// The entry and its item as they are now, locked for the rest of the decision's transaction.
async fn locked(submission: &Submission) -> laravel::Result<(Submission, Item)> {
    let (submission, item) = Submission::locked(submission.id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    if item.is_trashed() {
        invalid!(decision => "This entry is in the trash: restore it first.");
    }
    Ok((submission, item))
}
