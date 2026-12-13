//! What visitors send from a page: an answer to "Was this helpful?" and votes in its polls. Each
//! counts once a day per visitor (`support::fingerprint::visitor`), or once per account, with no
//! cookie. The page section asks `state` what this visitor already did and which results they see.

use laravel::auth::Auth;
use laravel::db;
use laravel::event::Event;
use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::{Value, json};

use cms_kernel::models::User;
use cms_kernel::support::{fingerprint, honeypot, i18n, turnstile};
use cms_module_pages::models::Page;

use crate::models::{Answer, Results, Vote};
use crate::polls::{self, Poll};

/// Someone voted in one of the page's polls. It carries nothing: each browser asks again for the
/// results it may see.
#[derive(Event)]
#[event(broadcast(public = "feedback.{page_id}", immediately))]
pub struct PollVoted {
    pub page_id: u64,
}

/// Who's answering: their account, or the visitor's hash for today.
async fn voter(user: Option<&User>, request: &Request) -> laravel::Result<String> {
    match user {
        Some(user) => Ok(format!("user:{}", user.id)),
        None => fingerprint::visitor(request).await,
    }
}

async fn live_page(id: u64) -> laravel::Result<Page> {
    match Page::live().filter(Page::id.eq(id)).first().await? {
        Some(page) => Ok(page),
        None => laravel::abort!(404),
    }
}

async fn sees_all_results(user: Option<&User>) -> laravel::Result<bool> {
    match user {
        Some(user) => user.can_do(cms_module_pages::permissions::PAGES_VIEW).await,
        None => Ok(false),
    }
}

/// What this visitor already sent on the page, and the results they may see.
pub async fn state(auth: Auth<User>, Params(id): Params<u64>, request: Request) -> laravel::Result<Json<Value>> {
    let page = live_page(id).await?;
    let user = auth.user().await?;
    let voter = voter(user.as_ref(), &request).await?;
    let staff = sees_all_results(user.as_ref()).await?;

    let answered = Answer::query()
        .filter(Answer::page_id.eq(page.id) & Answer::voter.eq(voter.as_str()))
        .first()
        .await?
        .is_some();

    let mut polls = Vec::new();
    for poll in polls::in_body(&page.body) {
        let votes = Vote::query()
            .filter(Vote::page_id.eq(page.id) & Vote::poll.eq(poll.key.as_str()))
            .get()
            .await?;
        let mine = votes.iter().find(|vote| vote.voter == voter).map(Vote::chosen);
        let shown = staff || (mine.is_some() && poll.public_results);
        polls.push(json!({
            "key": poll.key,
            "mine": mine,
            "results": shown.then(|| Results::of(&votes, poll.choices.len())),
        }));
    }

    Ok(Json(json!({ "answered": answered, "polls": polls })))
}

#[laravel::input]
#[validate(anyone)]
pub struct AnswerInput {
    helpful: bool,
    #[serde(default)]
    #[validate(max_length(2000))]
    comment: Option<String>,
    #[serde(default)]
    website: Option<String>,
    #[serde(default)]
    form_token: Option<String>,
    #[serde(default)]
    captcha: Option<String>,
}

pub async fn answer(
    auth: Auth<User>,
    Params(id): Params<u64>,
    answer: ValidRequest<AnswerInput>,
) -> laravel::Result<Redirect> {
    let (input, request) = answer.into_parts();
    let page = live_page(id).await?;
    if !crate::asks(&page).await? {
        laravel::abort!(404);
    }
    let comment = input
        .comment
        .as_deref()
        .map(str::trim)
        .filter(|comment| !comment.is_empty());
    // A comment goes through the same checks as the comments module's.
    if !honeypot::passes(input.website.as_deref(), input.form_token.as_deref()) {
        invalid!(form_token => "We couldn't send your message. Please reload the page and try again.");
    }
    if comment.is_some() && !turnstile::passes(input.captcha.as_deref()).await {
        invalid!(captcha => "Please complete the check that you're not a robot.");
    }

    let user = auth.user().await?;
    let voter = voter(user.as_ref(), &request).await?;
    let saved = create!(Answer {
        site_id: page.site_id,
        page_id: page.id,
        helpful: input.helpful,
        comment: comment.map(str::to_owned),
        locale: i18n::current(),
        voter: voter.as_str(),
        user_id: user.as_ref().map(|user| user.id),
    })
    .await;
    match saved {
        Ok(_) => {}
        Err(error) if db::is_unique_violation(&error) => {
            invalid!(helpful => "Thanks, we already have your answer for this page.");
        }
        Err(error) => return Err(error),
    }

    inertia::flash("toast", "Thanks for telling us.")?;
    Ok(Redirect::back())
}

#[laravel::input]
#[validate(anyone)]
pub struct VoteInput {
    #[validate(required)]
    choices: Vec<usize>,
}

pub async fn vote(
    auth: Auth<User>,
    Params((id, key)): Params<(u64, String)>,
    vote: ValidRequest<VoteInput>,
) -> laravel::Result<Redirect> {
    let (input, request) = vote.into_parts();
    let page = live_page(id).await?;
    let Some(poll) = polls::in_body(&page.body).into_iter().find(|poll| poll.key == key) else {
        laravel::abort!(404);
    };
    let Some(choices) = chosen(&poll, input.choices) else {
        invalid!(choices => "Choose one of the answers.");
    };

    let user = auth.user().await?;
    let voter = voter(user.as_ref(), &request).await?;
    let saved = create!(Vote {
        site_id: page.site_id,
        page_id: page.id,
        poll: poll.key.as_str(),
        choices: serde_json::to_string(&choices)?,
        voter: voter.as_str(),
        user_id: user.as_ref().map(|user| user.id),
    })
    .await;
    match saved {
        Ok(_) => {}
        Err(error) if db::is_unique_violation(&error) => match user {
            Some(_) => invalid!(choices => "You've already voted in this poll."),
            None => invalid!(choices => "You've already voted in this poll today."),
        },
        Err(error) => return Err(error),
    }

    if let Err(error) = laravel::broadcast::event(PollVoted { page_id: page.id }).await {
        laravel::report(error);
    }
    inertia::flash("toast", "Thanks for voting.")?;
    Ok(Redirect::back())
}

/// The choices sorted and without repeats, when they fit the poll.
fn chosen(poll: &Poll, mut choices: Vec<usize>) -> Option<Vec<usize>> {
    choices.sort_unstable();
    choices.dedup();
    let fits = !choices.is_empty()
        && choices.iter().all(|choice| *choice < poll.choices.len())
        && (poll.multiple || choices.len() == 1);
    fits.then_some(choices)
}
