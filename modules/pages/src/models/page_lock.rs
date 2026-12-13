use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;
use ts_rs::TS;

use crate::models::Page;
use cms_kernel::models::User;

/// A soft lock on a page's (or entry's) editor: who has it open for editing. Others see it read-only
/// until they take over. The editor's browser renews it every half minute while they're active, so
/// it lapses on its own when they leave or go idle.
#[model]
pub struct PageLock {
    pub id: u64,
    pub page_id: u64,
    pub user_id: u64,
    pub created_at: Timestamp,
    /// The holder's last heartbeat.
    pub updated_at: Timestamp,
}

/// A lock with no heartbeat for this long has lapsed.
pub const LOCK_TTL_SECONDS: i64 = 90;

/// Who holds a page's lock, as other editors see it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LockHolder {
    pub id: u64,
    pub name: String,
}

/// The answer to claiming a lock: whether you hold it now, and if not, who does.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct LockClaim {
    pub held: bool,
    pub holder: Option<LockHolder>,
}

impl PageLock {
    fn is_fresh(&self) -> bool {
        self.updated_at > laravel::now().minus(LOCK_TTL_SECONDS.seconds()).timestamp()
    }

    /// Takes or renews the lock for `user`. Someone else's live lock is only taken with `take_over`.
    pub async fn claim(page: &Page, user: &User, take_over: bool) -> laravel::Result<LockClaim> {
        let now = laravel::now().timestamp();

        match Self::first_where(Self::page_id.eq(page.id)).await? {
            None => {
                create!(PageLock {
                    page_id: page.id,
                    user_id: user.id
                })
                .await?;
            }
            Some(lock) if lock.user_id != user.id && lock.is_fresh() && !take_over => {
                return Ok(LockClaim {
                    held: false,
                    holder: holder_of(&lock).await?,
                });
            }
            Some(mut lock) => {
                update!(lock {
                    user_id: user.id,
                    updated_at: now
                })
                .await?;
            }
        }

        Ok(LockClaim {
            held: true,
            holder: None,
        })
    }

    /// Lets go of the lock, if `user` still holds it.
    pub async fn release(page: &Page, user: &User) -> laravel::Result<()> {
        Self::query()
            .filter(Self::page_id.eq(page.id) & Self::user_id.eq(user.id))
            .delete()
            .await?;

        Ok(())
    }

    /// Someone other than `user` who is editing the page right now.
    pub async fn other_holder(page: &Page, user: &User) -> laravel::Result<Option<LockHolder>> {
        match Self::first_where(Self::page_id.eq(page.id)).await? {
            Some(lock) if lock.user_id != user.id && lock.is_fresh() => holder_of(&lock).await,
            _ => Ok(None),
        }
    }

    /// Refuses a save that would overwrite someone else's work: while another editor holds the
    /// lock, or when the page changed since the form was loaded (`version` is the `updated_at` it
    /// was loaded with).
    pub async fn check_save(page: &Page, user: &User, version: Option<Timestamp>) -> laravel::Result<()> {
        if Self::other_holder(page, user).await?.is_some() {
            invalid!(lock => "Someone else is editing this page. Take over before saving.");
        }

        if version.is_some_and(|version| version != page.updated_at) {
            invalid!(version => "Someone else saved this page after you opened it. Copy your changes, load the latest version and save again.");
        }

        Ok(())
    }
}

async fn holder_of(lock: &PageLock) -> laravel::Result<Option<LockHolder>> {
    Ok(User::find(lock.user_id).await?.map(|user| LockHolder {
        id: user.id,
        name: user.name,
    }))
}
