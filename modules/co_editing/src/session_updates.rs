//! Changes to a session's document as people type: checked, stored, credited to who sent them and
//! passed on to the others' browsers.

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use cms_kernel::models::User;
use cms_module_pages::models::{Page, PagePolicy};

use crate::documents;
use crate::events::SessionUpdated;
use crate::models::{Author, Change, Session};
use crate::sessions::{self, Claim};

/// Waiting updates are merged into the session's state once there are this many.
const COMPACT_AFTER: u64 = 50;

#[laravel::input]
#[validate(authenticated)]
pub struct Sent {
    /// The session it's for: one discarded meanwhile refuses it.
    id: u64,
    /// The Yjs update, base64.
    #[validate(required, max_length(360000))]
    update: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    page: Page,
    Valid(input): Valid<Sent>,
) -> laravel::Result<Json<Claim>> {
    sessions::may_edit(&user, &page).await?;
    let Some(mut session) = Session::first_where(Session::id.eq(input.id) & Session::page_id.eq(page.id)).await? else {
        return Err(laravel::abort(409));
    };
    laravel::abort_unless(session.seeded, 409)?;

    let data = sessions::decode(&input.update)?;
    if data.len() > documents::MAX_UPDATE {
        invalid!(update => "That change is too big to share. Save the page, then go on.");
    }
    if documents::check(&data).is_err() {
        invalid!(update => "That isn't a change to this document.");
    }
    let waiting = Change::query().filter(Change::session_id.eq(session.id)).get().await?;
    let size = session.state.len() + waiting.iter().map(|change| change.data.len()).sum::<usize>() + data.len();
    if size > documents::MAX_DOCUMENT {
        invalid!(update => "This page is too big to edit together. Save it to keep your work.");
    }

    create!(Change {
        session_id: session.id,
        user_id: Some(user.id),
        data: &data,
        created_at: laravel::now(),
    })
    .await?;
    credit(&session, &user).await?;
    update!(session {
        updated_at: laravel::now().timestamp()
    })
    .await?;
    if waiting.len() as u64 + 1 >= COMPACT_AFTER {
        sessions::compact(&mut session).await?;
    }

    let updated = SessionUpdated {
        page_id: page.id,
        session: session.id,
        update: (data.len() <= documents::BROADCAST_LIMIT).then(|| BASE64.encode(&data)),
    };
    if let Err(error) = laravel::broadcast::event(updated).to_others().await {
        laravel::report(error);
    }
    Ok(Json(Claim { claimed: true }))
}

/// Notes `user` as having changed the document since the last save, and whether their role can
/// publish.
pub(crate) async fn credit(session: &Session, user: &User) -> laravel::Result<()> {
    let writer = !user.can(PagePolicy::publish, ()).await?;
    let mine = Author::query().filter(Author::session_id.eq(session.id) & Author::user_id.eq(user.id));
    if mine.clone().exists().await? {
        mine.update()
            .unsaved(true)
            .writer(writer)
            .updated_at(laravel::now().timestamp())
            .await?;
        return Ok(());
    }

    let created = create!(Author {
        session_id: session.id,
        user_id: user.id,
        writer: writer,
        unsaved: true,
    })
    .await;
    match created {
        Ok(_) => Ok(()),
        Err(error) if laravel::db::is_unique_violation(&error) => Ok(()),
        Err(error) => Err(error),
    }
}
