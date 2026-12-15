//! A page's shared editing session, as the editor's browser sees it: joining (`show`), starting
//! the document from the saved page (`store` claims the start, `update` sends it), and discarding
//! unsaved work (`destroy`). Changes arrive through `session_updates`. Returns JSON.

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;
use ts_rs::TS;

use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_module_pages::models::{Page, PageLock, PagePolicy};
use cms_module_pages::support::content_types;

use crate::documents;
use crate::events::SessionEnded;
use crate::models::{Author, Change, Session};

/// Someone claiming the start of a document has this long to send it before another may.
const SEEDING_SECONDS: i64 = 30;

/// A session as a browser joins it.
#[derive(Serialize, TS)]
#[ts(export, rename = "EditingSession")]
#[serde(rename_all = "camelCase")]
pub struct Joined {
    pub id: u64,
    /// The document has started; until then the first browser makes it from the saved page.
    pub seeded: bool,
    /// Someone else is starting it: ask again in a moment.
    pub starting: bool,
    /// Someone has the page open on its own (its lock), so it isn't shared until they leave.
    pub locked_by: Option<String>,
    /// What the browser lacks of the document (all of it, without `vector`), base64.
    pub update: String,
    /// What the server holds, as a state vector, so the browser sends what the server lacks.
    pub vector: String,
    /// The version a save from the session is checked against.
    #[ts(type = "string")]
    pub base: Timestamp,
    /// The page was saved some other way since `base`.
    pub changed: bool,
    /// Who changed the document since the last save, and when it last changed.
    pub unsaved: Vec<String>,
    #[ts(type = "string")]
    pub changed_at: Timestamp,
    /// Writers whose changes in it aren't live yet: publishing warns first.
    pub writers: Vec<String>,
}

/// The answer to claiming a document's start.
#[derive(Serialize, TS)]
#[ts(export, rename = "EditingSessionClaim")]
pub struct Claim {
    pub claimed: bool,
}

#[laravel::query]
pub struct Since {
    /// The browser's state vector, base64: it gets only what it lacks.
    vector: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Seed {
    id: u64,
    /// The document as it starts, base64.
    #[validate(required, max_length(400000))]
    seed: String,
    /// The page's `updated_at` the browser made it from.
    version: Timestamp,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Discard {
    id: u64,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    page: Page,
    Query(since): Query<Since>,
) -> laravel::Result<Json<Joined>> {
    may_edit(&user, &page).await?;
    let mut session = open(&page).await?;
    compact(&mut session).await?;

    let update = match since.vector.as_deref().map(decode).transpose()? {
        Some(vector) => match documents::missing(&session.state, &vector) {
            Ok(missing) => missing,
            Err(_) => invalid!(vector => "That isn't a state vector."),
        },
        None => session.state.clone(),
    };
    let vector = documents::vector(&session.state).map_err(broken)?;
    let starting =
        !session.seeded && session.seeding_by.is_some_and(|by| by != user.id) && session.seeding_at.is_some_and(fresh);
    let locked_by = match session.seeded {
        true => None,
        false => PageLock::other_holder(&page, &user).await?.map(|holder| holder.name),
    };
    let authors = Author::query()
        .filter(Author::session_id.eq(session.id))
        .order_by(Author::updated_at.desc())
        .get()
        .await?;

    Ok(Json(Joined {
        id: session.id,
        seeded: session.seeded,
        starting,
        locked_by,
        update: BASE64.encode(update),
        vector: BASE64.encode(vector),
        base: session.base,
        changed: session.seeded && session.base != page.updated_at,
        unsaved: names(authors.iter().filter(|author| author.unsaved)).await?,
        changed_at: session.updated_at,
        writers: names(authors.iter().filter(|author| author.writer)).await?,
    }))
}

/// Claims starting the document from the saved page, which the browser then sends (`update`).
/// Refused while someone has the page open on its own.
pub async fn store(Authenticated(user): Authenticated<User>, page: Page) -> laravel::Result<Json<Claim>> {
    may_edit(&user, &page).await?;
    let mut session = open(&page).await?;

    let taken = session.seeded
        || session
            .seeding_by
            .is_some_and(|by| by != user.id && session.seeding_at.is_some_and(fresh));
    if taken {
        return Ok(Json(Claim { claimed: false }));
    }
    if PageLock::other_holder(&page, &user).await?.is_some() {
        invalid!(lock => "Someone else is editing this page on their own.");
    }

    update!(session {
        seeding_by: Some(user.id),
        seeding_at: Some(laravel::now().timestamp()),
    })
    .await?;
    Ok(Json(Claim { claimed: true }))
}

/// The document as it starts, from the browser that claimed it.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    page: Page,
    Valid(input): Valid<Seed>,
) -> laravel::Result<Json<Claim>> {
    may_edit(&user, &page).await?;
    let Some(mut session) = Session::first_where(Session::id.eq(input.id) & Session::page_id.eq(page.id)).await? else {
        return Err(laravel::abort(409));
    };
    laravel::abort_if(session.seeded || session.seeding_by != Some(user.id), 409)?;
    if input.version != page.updated_at {
        invalid!(version => "Someone saved this page after you opened it. Load the latest version.");
    }

    let seed = decode(&input.seed)?;
    if seed.len() > documents::MAX_UPDATE || documents::check(&seed).is_err() {
        invalid!(seed => "That isn't a document this editor can share.");
    }

    update!(session {
        state: seed,
        seeded: true,
        base: page.updated_at,
        seeding_by: None::<u64>,
        seeding_at: None::<Timestamp>,
    })
    .await?;
    // The server can't read the seed to see that it's the saved page, so a writer who sends it
    // counts as having changed it: a publisher saving it live is asked first, as for any edit.
    if !user.can(PagePolicy::publish, ()).await? {
        crate::session_updates::credit(&session, &user).await?;
    }
    Ok(Json(Claim { claimed: true }))
}

/// Discards the session's unsaved work: the next person to open the page starts from the saved
/// version, and those in it now start again.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    page: Page,
    Valid(input): Valid<Discard>,
) -> laravel::Result<Json<Claim>> {
    may_edit(&user, &page).await?;
    let Some(session) = Session::first_where(Session::id.eq(input.id) & Session::page_id.eq(page.id)).await? else {
        return Ok(Json(Claim { claimed: false }));
    };
    let unsaved = Author::query()
        .filter(Author::session_id.eq(session.id) & Author::unsaved.eq(true))
        .exists()
        .await?;
    end(&page, session, &user.name).await?;

    if unsaved {
        Entry::new(
            "co_editing.discarded",
            format!("Discarded unsaved changes to “{}”", page.title),
        )
        .by(user.id)
        .on("page", page.id)
        .record()
        .await;
    }
    Ok(Json(Claim { claimed: true }))
}

/// Deletes `session` and tells the browsers in it.
pub async fn end(page: &Page, session: Session, by: &str) -> laravel::Result<()> {
    let id = session.id;
    session.delete().await?;
    let ended = SessionEnded {
        page_id: page.id,
        session: id,
        by: by.to_owned(),
    };
    if let Err(error) = laravel::broadcast::event(ended).await {
        laravel::report(error);
    }
    Ok(())
}

/// Only pages are shared, by people who may edit them.
pub async fn may_edit(user: &User, page: &Page) -> laravel::Result<()> {
    laravel::abort_unless(content_types::of(page).key == content_types::PAGE.key, 404)?;
    user.authorize(PagePolicy::update, page).await
}

/// The page's session, started (empty, waiting for its first browser) if it has none.
pub async fn open(page: &Page) -> laravel::Result<Session> {
    if let Some(session) = of(page).await? {
        return Ok(session);
    }
    let created = create!(Session {
        page_id: page.id,
        locale: "",
        base: page.updated_at,
        state: documents::empty(),
        seeded: false,
    })
    .await;
    match created {
        Ok(session) => Ok(session),
        // Someone else's request started it a moment ago.
        Err(error) if laravel::db::is_unique_violation(&error) => of(page)
            .await?
            .ok_or_else(|| laravel::Error::msg("the editing session vanished")),
        Err(error) => Err(error),
    }
}

pub async fn of(page: &Page) -> laravel::Result<Option<Session>> {
    Session::first_where(Session::page_id.eq(page.id) & Session::locale.eq("")).await
}

/// Merges the updates waiting for `session` into its state.
pub async fn compact(session: &mut Session) -> laravel::Result<()> {
    let waiting = Change::query()
        .filter(Change::session_id.eq(session.id))
        .order_by(Change::id.asc())
        .get()
        .await?;
    let Some(last) = waiting.last().map(|change| change.id) else {
        return Ok(());
    };

    let state = documents::merge(std::iter::once(&session.state).chain(waiting.iter().map(|change| &change.data)))
        .map_err(broken)?;
    update!(session { state: state }).await?;
    Change::query()
        .filter(Change::session_id.eq(session.id) & Change::id.le(last))
        .delete()
        .await?;
    Ok(())
}

/// The names of `authors`, newest change first.
pub async fn names(authors: impl Iterator<Item = &Author>) -> laravel::Result<Vec<String>> {
    let mut names = Vec::new();
    for author in authors {
        if let Some(user) = User::find(author.user_id).await? {
            names.push(user.name);
        }
    }
    Ok(names)
}

pub fn decode(text: &str) -> laravel::Result<Vec<u8>> {
    match BASE64.decode(text) {
        Ok(bytes) => Ok(bytes),
        Err(_) => invalid!(update => "That isn't base64."),
    }
}

fn fresh(at: Timestamp) -> bool {
    at > laravel::now().minus(SEEDING_SECONDS.seconds()).timestamp()
}

/// Updates are checked as they arrive, so a stored one that can't be read means a bug.
pub fn broken(error: documents::Error) -> laravel::Error {
    laravel::Error::msg(format!("a shared document couldn't be read: {error}"))
}
