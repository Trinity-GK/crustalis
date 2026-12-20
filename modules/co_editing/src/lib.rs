//! Co-editing (docs/features/co-editing.md): several people edit a page at once. Their browsers
//! share one Yjs document per page, which this module keeps (`documents`, with `yrs`) and passes
//! between them over the page's presence channel. It replaces the page's lock while it's on and
//! live updates work; a save is still the page's normal save. Off with `CO_EDITING_ENABLED=false`,
//! removed with `npm run module:remove co_editing`.

pub mod documents;
pub mod events;
pub mod models;
pub mod session_updates;
pub mod sessions;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::console::{Console, command};
use laravel::http::middleware::Throttle;
use laravel::model::update;
use laravel::prelude::*;
use laravel::schedule::{self, Schedule};
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::config::schedule::ScheduleConfig;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{AccountHooks, Check, Extensions, Module, SectionFuture, Task};
use cms_kernel::support::audit::Entry;
use cms_kernel::support::realtime;
use cms_module_pages::hooks::{PageHooks, SessionSave, VersionFuture};
use cms_module_pages::models::{Page, PagePolicy};
use cms_module_pages::support::content_types;

use crate::events::SessionSaved;
use crate::models::{Author, Change, Session};

pub static MODULE: CoEditing = CoEditing;

pub struct CoEditing;

/// Sessions nobody has changed for this long are deleted with their unsaved work.
pub const KEEP_DAYS: i64 = 14;

#[derive(Debug, Clone, Section)]
pub struct CoEditingConfig {
    /// Whether pages are shared; off, every page uses its lock.
    #[env("CO_EDITING_ENABLED", default = true)]
    pub enabled: bool,
    /// When `co_editing:prune` runs, as a cron expression in UTC; `off` stops it.
    #[env("SCHEDULE_CO_EDITING_PRUNE", default = "10 4 * * *")]
    pub prune_schedule: String,
}

impl Module for CoEditing {
    fn name(&self) -> &'static str {
        "co_editing"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<CoEditingConfig>().enabled
    }

    /// Live editing sessions, written as staff type.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &["co_editing_authors", "co_editing_sessions", "co_editing_updates"]
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn AccountHooks>(self);
        extensions.add::<dyn PageHooks>(self);
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if !role.serves_admin() {
            return;
        }
        // The same guards as the page editor; who may edit each page is checked per request.
        route
            .prefix("/admin/pages/{page}/session")
            .middleware((
                Authenticate,
                require_permission(Permission::AdminAccess),
                require_verified_email,
                require_staff_two_factor,
            ))
            .group(|route| {
                route
                    .get("/", sessions::show)
                    .middleware(Throttle::per_minute(120).bucket("co-editing-sessions"));
                route
                    .post("/", sessions::store)
                    .middleware(Throttle::per_minute(30).bucket("co-editing-starts"));
                route
                    .put("/", sessions::update)
                    .middleware(Throttle::per_minute(30).bucket("co-editing-starts"));
                route.delete("/", sessions::destroy);
                // Typing sends a change every few hundred milliseconds.
                route
                    .post("/updates", session_updates::store)
                    .middleware(Throttle::per_minute(900).bucket("co-editing-updates"));
            });
    }

    fn checks(&self, _config: &Config) -> Vec<Check> {
        match realtime::client() {
            Some(_) => Vec::new(),
            None => vec![Check::warning(
                "Live updates are off (BROADCAST_CONNECTION), so pages keep their lock instead of being shared.",
            )],
        }
    }
}

impl AccountHooks for CoEditing {
    /// The document stays as written, like the page's revisions; who sent each change goes.
    fn forget<'a>(&'a self, user: &'a User) -> Task<'a> {
        Box::pin(async move {
            Change::query()
                .filter(Change::user_id.eq(user.id))
                .update()
                .user_id(None::<u64>)
                .await?;
            Author::query().filter(Author::user_id.eq(user.id)).delete().await?;
            Ok(())
        })
    }
}

impl PageHooks for CoEditing {
    /// Pages (not other content types) are shared while live updates work.
    fn editing_session<'a>(&'a self, page: &'a Page, _user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            if content_types::of(page).key != content_types::PAGE.key || realtime::client().is_none() {
                return Ok(None);
            }
            Ok(Some(json!({ "url": format!("/admin/pages/{}/session", page.id) })))
        })
    }

    /// While a writer's changes in the session aren't live, a save that would publish them warns
    /// first, unless the person saving already chose to publish anyway.
    fn session_saving<'a>(&'a self, page: &'a Page, user: &'a User, save: &'a SessionSave) -> VersionFuture<'a> {
        Box::pin(async move {
            let Some(session) =
                Session::first_where(Session::id.eq(save.session) & Session::page_id.eq(page.id)).await?
            else {
                invalid!(session => "This editing session has ended. Reload the page to go on.");
            };
            let can_publish = user.can(PagePolicy::publish, ()).await?;
            if save.goes_live && can_publish && !save.publish_anyway && !writers(&session, user).await?.is_empty() {
                invalid!(publish_anyway => "A writer is working in this page. Their changes need approval.");
            }
            Ok(Some(session.base))
        })
    }

    fn session_saved<'a>(&'a self, page: &'a Page, user: &'a User, save: &'a SessionSave, proposed: bool) -> Task<'a> {
        Box::pin(async move {
            let Some(mut session) =
                Session::first_where(Session::id.eq(save.session) & Session::page_id.eq(page.id)).await?
            else {
                return Ok(());
            };
            sessions::compact(&mut session).await?;
            let authors = Author::query().filter(Author::session_id.eq(session.id)).get().await?;
            let others = |keep: fn(&Author) -> bool| authors.iter().filter(move |a| a.user_id != user.id && keep(a));
            let with = sessions::names(others(|author| author.unsaved)).await?;
            let approved = sessions::names(others(|author| author.writer)).await?;

            let live = !proposed && save.goes_live;
            Entry::new("co_editing.saved", saved_description(page, &with, proposed))
                .by(user.id)
                .on("page", page.id)
                .with(json!({ "with": with, "proposed": proposed }))
                .record()
                .await;
            if live && !approved.is_empty() {
                Entry::new(
                    "co_editing.approved",
                    format!("Published changes by {} to “{}”", approved.join(", "), page.title),
                )
                .by(user.id)
                .on("page", page.id)
                .with(json!({ "writers": approved }))
                .record()
                .await;
            }

            // The saved changes are no one's unsaved work now; a writer's stay until they're live.
            let session_authors = Author::query().filter(Author::session_id.eq(session.id));
            match live {
                true => session_authors.delete().await?,
                false => {
                    session_authors
                        .clone()
                        .filter(Author::writer.eq(false))
                        .delete()
                        .await?;
                    session_authors.update().unsaved(false).await?
                }
            };

            // The save moved the page on; a proposal leaves it as it was.
            let base = match proposed {
                true => session.base,
                false => page.updated_at,
            };
            update!(session { base: base }).await?;

            let saved = SessionSaved {
                page_id: page.id,
                session: session.id,
                by: user.name.clone(),
                base: base.to_string(),
                proposed,
            };
            if let Err(error) = laravel::broadcast::event(saved).await {
                laravel::report(error);
            }

            // A document near its limit starts again from the saved page, which is what it holds.
            if session.state.len() > documents::MAX_DOCUMENT / 2 && !proposed {
                sessions::end(page, session, &user.name).await?;
            }
            Ok(())
        })
    }
}

fn saved_description(page: &Page, with: &[String], proposed: bool) -> String {
    let what = match proposed {
        true => "Sent changes to",
        false => "Saved",
    };
    match with.is_empty() {
        true => format!("{what} “{}” from a shared session", page.title),
        false => format!("{what} “{}” with {}", page.title, with.join(", ")),
    }
}

/// The writers other than `user` whose changes in `session` aren't live yet.
pub async fn writers(session: &Session, user: &User) -> laravel::Result<Vec<String>> {
    let authors = Author::query()
        .filter(Author::session_id.eq(session.id) & Author::writer.eq(true) & Author::user_id.ne(user.id))
        .get()
        .await?;
    sessions::names(authors.iter()).await
}

/// Deletes sessions nobody has changed for [`KEEP_DAYS`] days, with their unsaved work.
#[command("co_editing:prune")]
pub async fn prune(console: &mut Console) -> laravel::Result<()> {
    let deleted = prune_sessions(laravel::now().minus(KEEP_DAYS.days()).timestamp()).await?;
    console.info(format!(
        "Deleted {deleted} editing session(s) unchanged for {KEEP_DAYS} days."
    ));
    Ok(())
}

pub async fn prune_sessions(before: Timestamp) -> laravel::Result<u64> {
    Session::query().filter(Session::updated_at.lt(before)).delete().await
}

#[schedule::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    let co_editing = config.section::<CoEditingConfig>();
    if !co_editing.enabled {
        return;
    }
    if let Some(expression) = ScheduleConfig::when(&co_editing.prune_schedule) {
        schedule
            .command("co_editing:prune")
            .cron(expression)
            .on_one_runner()
            .without_overlapping();
    }
}
