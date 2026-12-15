//! `/submissions`: a member's own entries (SUBMIT-1). They write one of a type staff opened, save it
//! as a draft, send it (live at once, or waiting for review), edit it and withdraw it.

use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{InvalidInput, invalid};
use serde::Serialize;
use serde_json::{Map, Value, json};
use ts_rs::TS;

use cms_kernel::models::User;
use cms_kernel::notices::{self, Audience, Notice};
use cms_kernel::support::i18n;
use cms_kernel::support::seo;
use cms_module_media::models::Media;
use cms_module_pages::models::{Page as Item, PageStatus};
use cms_module_pages::support::content_types::{self, ContentType};
use cms_module_pages::support::slugs;

use crate::fields;
use crate::models::{State, Submission, SubmissionPicture, SubmissionType};
use crate::{MANAGE, WAITING_NOTICE};

/// A member's entry as their list and form show it.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemberEntry {
    pub id: u64,
    pub title: String,
    pub summary: String,
    pub body: String,
    pub content_type: String,
    /// The type's name, such as "Recipe".
    pub kind: String,
    pub state: State,
    /// Staff took it out of the site (to the trash): it can only be withdrawn.
    pub removed: bool,
    pub reason: Option<String>,
    /// Where it is on the site, while it's live.
    pub url: Option<String>,
    #[ts(type = "Record<string, unknown>")]
    pub values: Map<String, Value>,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

/// A picture a member uploaded, to pick for a field or put in their Markdown.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemberPicture {
    pub id: u64,
    pub name: String,
    /// The address to put in Markdown.
    pub url: String,
    pub thumb: String,
}

/// A type a member may post, as the list's "New" buttons and the form show it.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OpenType {
    pub key: String,
    pub singular: String,
    pub plural: String,
    /// Entries wait for staff before they go live.
    pub review: bool,
}

#[laravel::query]
pub struct NewOf {
    #[default]
    kind: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct EntryInput {
    /// The type of a new entry; an existing one keeps its own.
    #[serde(default)]
    #[validate(max_length(64))]
    pub content_type: String,
    #[validate(required, max_length(255))]
    pub title: String,
    #[validate(max_length(500))]
    pub summary: Option<String>,
    #[validate(required, max_length(20000))]
    pub body: String,
    /// Checked against the type's fields by `ContentType::check`, and by `fields::check_values`.
    #[serde(default)]
    pub fields: Map<String, Value>,
    /// Send it now (for review, or live); otherwise it's saved as it stands.
    #[serde(default)]
    pub send: bool,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    seo::describe("Your submissions", None).await?;
    let submissions = Submission::on_site()
        .filter(Submission::user_id.eq(user.id))
        .order_by(Submission::updated_at.desc())
        .get()
        .await?;
    let items = Item::on_site()
        .filter(
            Item::id.is_in(
                submissions
                    .iter()
                    .map(|submission| submission.page_id)
                    .collect::<Vec<_>>(),
            ),
        )
        .get()
        .await?;
    let entries: Vec<MemberEntry> = submissions
        .iter()
        .filter_map(|submission| {
            let item = items.iter().find(|item| item.id == submission.page_id)?;
            Some(view(submission, item))
        })
        .collect();

    Ok(inertia::render(
        "submissions/Index",
        props! {
            "entries" => entries,
            "types" => open_types().await?,
        },
    ))
}

pub async fn create(Authenticated(user): Authenticated<User>, Query(new): Query<NewOf>) -> laravel::Result<Page> {
    let (kind, settings) = open_type(&new.kind).await?;
    seo::describe("New submission", None).await?;

    Ok(inertia::render(
        "submissions/Form",
        props! {
            "contentType" => kind,
            "review" => settings.review,
            "entry" => None::<MemberEntry>,
            "pictures" => pictures(user.id).await?,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<EntryInput>,
) -> laravel::Result<Redirect> {
    let (kind, settings) = open_type(&input.content_type).await?;
    within_limits(&user, kind, &settings).await?;
    let fields = checked(&user, kind, &input, None).await?;
    let state = sent_state(State::Draft, input.send, settings.review);

    let item = create!(Item {
        author_id: user.id,
        content_type: kind.key,
        title: input.title.trim(),
        slug: free_slug(&input.title, kind, None).await?,
        excerpt: summary(&input),
        body: input.body.replace("\r\n", "\n"),
        status: status(state),
        published_at: (state == State::Live).then(|| laravel::now().timestamp()),
        fields: fields,
    })
    .await?;
    let made = create!(Submission {
        page_id: item.id,
        user_id: user.id,
        content_type: kind.key,
        state: state,
        sent_at: (state != State::Draft).then(|| laravel::now().timestamp()),
    })
    .await;
    let submission = match made {
        Ok(submission) => submission,
        Err(error) => {
            item.delete().await?;
            return Err(error);
        }
    };
    if state == State::Waiting {
        tell_staff(&submission, &item).await;
    }
    inertia::flash("toast", saved_message(state))?;

    Ok(Redirect::to(format!("/submissions/{}/edit", submission.id)))
}

pub async fn edit(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Page> {
    let (submission, item) = Submission::owned(user.id, id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    let kind = content_types::find(&submission.content_type).ok_or_else(|| laravel::abort(404))?;
    let settings = SubmissionType::of(kind.key).await?;
    seo::describe("Edit submission", None).await?;

    Ok(inertia::render(
        "submissions/Form",
        props! {
            "contentType" => kind,
            "review" => settings.is_none_or(|settings| reviewed(&submission, &settings)),
            "entry" => Some(view(&submission, &item)),
            "pictures" => pictures(user.id).await?,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(input): Valid<EntryInput>,
) -> laravel::Result<Redirect> {
    let (submission, _) = Submission::owned(user.id, id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    let (kind, settings) = open_type(&submission.content_type).await?;
    let fields = checked(&user, kind, &input, Some(submission.page_id)).await?;

    // Locked, so a decision staff make meanwhile is either seen here or waits for this save.
    let (submission, item, was, state) = db::transaction_with_attempts(3, async |_| {
        let (mut submission, mut item) = Submission::locked(id).await?.ok_or_else(|| laravel::abort(404))?;
        if item.is_trashed() {
            invalid!(title => "Staff removed this entry, so it can't be changed. You can withdraw it.");
        }
        let was = submission.state;
        let state = sent_state(was, input.send, reviewed(&submission, &settings));
        // An entry keeps its address once it has been sent: links to it may be out there.
        let slug = match submission.sent_at {
            None => free_slug(&input.title, kind, Some(item.id)).await?,
            Some(_) => item.slug.clone(),
        };
        let published_at = match state {
            State::Live => Some(item.published_at.unwrap_or_else(|| laravel::now().timestamp())),
            _ => None,
        };

        update!(item {
            title: input.title.trim(),
            slug: slug,
            excerpt: summary(&input),
            body: input.body.replace("\r\n", "\n"),
            status: status(state),
            published_at: published_at,
            fields: fields.clone(),
        })
        .await?;
        let sent = state != was || (input.send && state != State::Live);
        update!(submission {
            state: state,
            reason: match sent {
                true => None,
                false => submission.reason.clone(),
            },
            sent_at: match sent {
                true => Some(laravel::now().timestamp()),
                false => submission.sent_at,
            },
        })
        .await?;
        Ok((submission, item, was, state))
    })
    .await?;
    if state == State::Waiting && was != State::Waiting {
        tell_staff(&submission, &item).await;
    }
    inertia::flash("toast", saved_message(state))?;

    Ok(Redirect::back())
}

/// Withdraws an entry: it and its item are deleted. Its pictures stay, for another entry.
pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    let (_, item) = Submission::owned(user.id, id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    item.delete().await?;
    inertia::flash("toast", "Entry withdrawn.")?;

    Ok(Redirect::to("/submissions"))
}

/// The type `key` and its settings, while members may post it: open, served, and with only fields
/// the form can fill in (SUBMIT-2). Anything else is a 404.
pub async fn open_type(key: &str) -> laravel::Result<(&'static ContentType, SubmissionType)> {
    let kind = content_types::find(key).ok_or_else(|| laravel::abort(404))?;
    let settings = SubmissionType::of(kind.key).await?.filter(|settings| settings.open);
    match settings {
        Some(settings) if fields::unhandled(kind).is_empty() && kind.key != content_types::PAGE.key => {
            Ok((kind, settings))
        }
        _ => Err(laravel::abort(404)),
    }
}

/// The types open to members on this site.
pub async fn open_types() -> laravel::Result<Vec<OpenType>> {
    let mut types = Vec::new();
    for settings in SubmissionType::opened().await? {
        let Ok((kind, settings)) = open_type(&settings.content_type).await else {
            continue;
        };
        types.push(OpenType {
            key: kind.key.to_owned(),
            singular: i18n::trans(kind.singular),
            plural: i18n::trans(kind.plural),
            review: settings.review,
        });
    }
    Ok(types)
}

/// Refuses a new entry beyond the type's limits for `user` (SUBMIT-4).
async fn within_limits(user: &User, kind: &ContentType, settings: &SubmissionType) -> laravel::Result<()> {
    let mine = || {
        Submission::on_site()
            .filter(Submission::user_id.eq(user.id))
            .filter(Submission::content_type.eq(kind.key))
    };
    let today = mine()
        .filter(Submission::created_at.gt(laravel::now().minus(1.days()).timestamp()))
        .count()
        .await?;
    if today >= u64::try_from(settings.per_day).unwrap_or(0) {
        invalid!(title => say("You've started :count of these today, the most a day. Try again tomorrow.", today));
    }
    let open = mine()
        .filter(Submission::state.is_in(State::OPEN.to_vec()))
        .count()
        .await?;
    if open >= u64::try_from(settings.open_limit).unwrap_or(0) {
        invalid!(title => say("You have :count of these that aren't live yet, the most at once. Send or withdraw one first.", open));
    }
    Ok(())
}

fn say(text: &str, count: u64) -> String {
    i18n::translate_with(&i18n::current(), text, &[("count", &count.to_string())])
}

/// What the member may store as the type's fields: the editor's checks, then that their Markdown has
/// no HTML or blocks and their pictures are their own (SUBMIT-3).
async fn checked(
    user: &User,
    kind: &ContentType,
    input: &EntryInput,
    own_id: Option<u64>,
) -> laravel::Result<Option<String>> {
    let pictures = SubmissionPicture::of(user.id).await?;
    let urls = fields::picture_urls(&pictures);
    let mut errors = InvalidInput::new();
    // Titles go into staff's email subjects and the site's headings as they are.
    if !fields::is_plain_line(&input.title) {
        errors.add("title", i18n::trans("Use only ordinary characters, on one line."));
    }
    if input
        .summary
        .as_deref()
        .is_some_and(|summary| !fields::is_plain_line(summary))
    {
        errors.add("summary", i18n::trans("Use only ordinary characters, on one line."));
    }
    fields::check_markdown("body", &input.body, &urls, &mut errors);
    fields::check_values(kind, &input.fields, &pictures, &urls, &mut errors);
    if !errors.is_empty() {
        return Err(errors.into());
    }
    kind.check(&input.fields, own_id).await
}

/// Whether the entry waits for staff when sent: its type's setting, and always after staff sent it
/// back or took it down (SUBMIT-7).
fn reviewed(submission: &Submission, settings: &SubmissionType) -> bool {
    settings.review || submission.state == State::Returned
}

/// Where an entry in `was` goes when its member saves it, sending it or not (SUBMIT-5): a live
/// entry of a reviewed type waits for review again.
fn sent_state(was: State, send: bool, review: bool) -> State {
    let sent = match review {
        true => State::Waiting,
        false => State::Live,
    };
    match was {
        State::Draft | State::Returned if !send => was,
        State::Waiting if !review => State::Live,
        State::Waiting => State::Waiting,
        _ => sent,
    }
}

fn status(state: State) -> PageStatus {
    match state {
        State::Live => PageStatus::Published,
        _ => PageStatus::Draft,
    }
}

fn summary(input: &EntryInput) -> Option<String> {
    input
        .summary
        .as_deref()
        .map(str::trim)
        .filter(|summary| !summary.is_empty())
        .map(str::to_owned)
}

fn saved_message(state: State) -> &'static str {
    match state {
        State::Draft | State::Returned => "Draft saved.",
        State::Waiting => "Sent for review.",
        State::Live => "Your entry is live.",
    }
}

/// A slug from `title` no other item of the site has: the title's, then numbered, then random.
async fn free_slug(title: &str, kind: &ContentType, own_id: Option<u64>) -> laravel::Result<String> {
    let (base, _) = slugs::generate(title, kind.key).await?;
    let base: String = base
        .chars()
        .take(80)
        .collect::<String>()
        .trim_end_matches('-')
        .to_owned();
    for number in 1..=20 {
        let slug = match number {
            1 => base.clone(),
            _ => format!("{base}-{number}"),
        };
        let taken = Item::on_site()
            .filter(Item::slug.eq(slug.as_str()))
            .filter(Item::id.ne(own_id.unwrap_or(0)))
            .exists()
            .await?;
        if !taken {
            return Ok(slug);
        }
    }
    Ok(format!("{base}-{}", laravel::str::random(6).to_ascii_lowercase()))
}

/// Tells staff who review entries that one is waiting.
async fn tell_staff(submission: &Submission, item: &Item) {
    notices::send(
        Notice::new(
            WAITING_NOTICE,
            Audience::Permission(MANAGE),
            "Waiting for review: :title",
        )
        .with("title", item.title.clone())
        .link(format!("/admin/submissions/{}", submission.id)),
    )
    .await;
}

pub fn view(submission: &Submission, item: &Item) -> MemberEntry {
    let kind = content_types::of(item);
    MemberEntry {
        id: submission.id,
        title: item.title.clone(),
        summary: item.excerpt.clone().unwrap_or_default(),
        body: item.body.clone(),
        content_type: submission.content_type.clone(),
        kind: i18n::trans(kind.singular),
        state: submission.state,
        removed: item.is_trashed(),
        reason: submission.reason.clone(),
        url: item.is_live().then(|| item.url_in("", item.address())),
        values: kind.values(item).into_iter().collect(),
        updated_at: item.updated_at,
    }
}

pub async fn pictures(user_id: u64) -> laravel::Result<Vec<MemberPicture>> {
    Ok(SubmissionPicture::of(user_id).await?.iter().map(picture_view).collect())
}

pub fn picture_view(media: &Media) -> MemberPicture {
    let urls = media.urls();
    MemberPicture {
        id: media.id,
        name: media.original_name.clone(),
        url: urls.large,
        thumb: urls.thumb,
    }
}

/// The entry's state for the data export.
pub fn export(submission: &Submission, item: &Item) -> Value {
    json!({
        "site_id": submission.site_id,
        "content_type": submission.content_type,
        "title": item.title,
        "summary": item.excerpt,
        "body": item.body,
        "fields": item.fields.as_deref().and_then(|fields| serde_json::from_str::<Value>(fields).ok()),
        "state": submission.state,
        "reason": submission.reason,
        "created_at": submission.created_at,
        "sent_at": submission.sent_at,
    })
}
