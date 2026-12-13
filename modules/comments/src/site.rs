//! Posting a comment from a page. Who may post, and whether it shows at once, follows the module's
//! settings; moderators get an email either way, unless it's spam.

use laravel::auth::Auth;
use laravel::inertia;
use laravel::mail;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, invalid};
use serde_json::json;

use crate::mail::NewCommentEmail;
use crate::models::{Comment, CommentView, Status};
use crate::{CommentPublished, MODERATE, NEW_COMMENT, ON_MINE, guests_allowed, open};
use cms_kernel::events::{self, Person};
use cms_kernel::models::User;
use cms_kernel::modules::settings;
use cms_kernel::notices::{self, Audience, Channel, Notice};
use cms_kernel::support::i18n::{self};
use cms_kernel::support::sites;
use cms_kernel::support::{honeypot, turnstile};
use cms_module_pages::models::Page;

#[laravel::input]
#[validate(anyone)]
pub struct NewComment {
    #[validate(required)]
    page_id: u64,
    #[serde(default)]
    parent_id: Option<u64>,
    #[serde(default)]
    #[validate(max_length(80))]
    name: Option<String>,
    #[serde(default)]
    #[validate(email, max_length(255))]
    email: Option<String>,
    #[validate(required, min_length(2), max_length(5000))]
    body: String,
    #[serde(default)]
    website: Option<String>,
    #[serde(default)]
    form_token: Option<String>,
    #[serde(default)]
    captcha: Option<String>,
}

pub async fn store(auth: Auth<User>, Valid(input): Valid<NewComment>) -> laravel::Result<Redirect> {
    if !honeypot::passes(input.website.as_deref(), input.form_token.as_deref()) {
        invalid!(form_token => "We couldn't send your message. Please reload the page and try again.");
    }
    if !turnstile::passes(input.captcha.as_deref()).await {
        invalid!(captcha => "Please complete the check that you're not a robot.");
    }

    let Some(page) = Page::on_site().filter(Page::id.eq(input.page_id)).first().await? else {
        invalid!(body => "Comments are closed here.");
    };
    if !open(&page).await? {
        invalid!(body => "Comments are closed here.");
    }

    let user = auth.user().await?;
    let (name, email) = match &user {
        Some(user) => (user.name.clone(), user.email.to_lowercase()),
        None if !guests_allowed().await? => invalid!(body => "Sign in to comment."),
        None => guest(&input)?,
    };

    let parent_id = match input.parent_id {
        None => None,
        Some(id) => match Comment::find(id).await? {
            // Replies go one level deep: answering a reply answers its thread.
            Some(parent) if parent.page_id == page.id && parent.has_status(Status::Approved) => {
                Some(parent.parent_id.unwrap_or(parent.id))
            }
            _ => invalid!(body => "That comment can't be answered anymore."),
        },
    };

    let status = status_for(user.as_ref(), &email).await?;
    let comment = create!(Comment {
        page_id: page.id,
        parent_id,
        user_id: user.as_ref().map(|user| user.id),
        name: name.as_str(),
        email: email.as_str(),
        body: input.body.trim(),
        status: status.as_str(),
        locale: i18n::current(),
        approved_at: (status == Status::Approved).then(|| laravel::now().timestamp()),
    })
    .await?;

    if status == Status::Approved {
        publish(&comment).await;
    }
    if status != Status::Spam {
        notify(&page, &comment).await?;
        announce("comment.created", &comment, &page).await;
    }

    // A comment marked as spam reads like any other held comment, so a spammer learns nothing.
    inertia::flash(
        "toast",
        match status {
            Status::Approved => "Thanks! Your comment is published.",
            _ => "Thanks! Your comment will appear once a moderator approves it.",
        },
    )?;

    Ok(Redirect::back())
}

/// The approved comments under a page, oldest first, each followed by its replies.
pub async fn thread(page_id: u64) -> laravel::Result<Vec<CommentView>> {
    let comments = Comment::query()
        .filter(Comment::page_id.eq(page_id))
        .filter(Comment::status.eq(Status::Approved.as_str()))
        .order_by(Comment::id.asc())
        .get()
        .await?;
    let mut thread = Vec::with_capacity(comments.len());
    for comment in comments.iter().filter(|comment| comment.parent_id.is_none()) {
        thread.push(comment.view());
        thread.extend(
            comments
                .iter()
                .filter(|reply| reply.parent_id == Some(comment.id))
                .map(Comment::view),
        );
    }
    Ok(thread)
}

/// Shows an approved comment to everyone reading the page right now.
pub async fn publish(comment: &Comment) {
    cms_kernel::emit!(CommentPublished {
        page_id: comment.page_id,
        comment: comment.view(),
    });

    // The author hears about it once it shows, not about comments still waiting or marked spam.
    let page = match Page::on_site().find(comment.page_id).await {
        Ok(Some(page)) => page,
        Ok(None) => return,
        Err(error) => return laravel::report(error),
    };
    announce("comment.approved", comment, &page).await;
    if let Some(author) = page.author_id {
        notices::send(
            Notice::new(ON_MINE, Audience::User(author), ":name commented on “:title”")
                .with("name", &comment.name)
                .with("title", &page.title)
                .link("/admin/comments?status=approved")
                .by(comment.user_id),
        )
        .await;
    }
}

/// For plugins that hear `name` (with the `people` capability): the comment, its page, and its
/// author as a person token.
async fn announce(name: &'static str, comment: &Comment, page: &Page) {
    let site_url = sites::url_of(page.site_id).await.unwrap_or_default();
    let author = match comment.user_id {
        Some(id) => Person::User(id),
        None => Person::Address(comment.email.clone()),
    };
    events::announce(
        name,
        json!({
            "id": comment.id,
            "page_id": page.id,
            "page_title": page.title,
            "page_url": format!("{site_url}{}", page.url_in(&comment.locale, page.address())),
            "name": comment.name,
            "locale": comment.locale,
        }),
        vec![("author", author)],
    )
    .await;
}

fn guest(input: &NewComment) -> laravel::Result<(String, String)> {
    let name = input.name.as_deref().map(str::trim).unwrap_or_default();
    let email = input.email.as_deref().map(str::trim).unwrap_or_default().to_lowercase();
    let mut errors = InvalidInput::new();
    if name.is_empty() {
        errors.add("name", "Tell us your name.");
    }
    if email.is_empty() {
        errors.add("email", "Enter your email address; it isn't shown.");
    }
    match errors.is_empty() {
        true => Ok((name.to_owned(), email)),
        false => Err(errors.into()),
    }
}

/// Spam before means spam again; approved before means approved now, when the settings say so;
/// anything else waits for a moderator. History counts by account for people signed in. A guest
/// can type anyone's address, so a guest is never approved by it, and only guests who used that
/// address are held back by its spam.
async fn status_for(user: Option<&User>, email: &str) -> laravel::Result<Status> {
    let earlier = |status: Status| {
        let query = Comment::query().filter(Comment::status.eq(status.as_str()));
        match user {
            Some(user) => query.filter(Comment::user_id.eq(user.id)),
            None => query
                .filter(Comment::email.eq(email))
                .filter(Comment::user_id.is_null()),
        }
        .count()
    };
    if earlier(Status::Spam).await? > 0 {
        return Ok(Status::Spam);
    }
    let returning = settings::of("comments".to_owned()).await?.text("approval") != "all";
    if returning && user.is_some() && earlier(Status::Approved).await? > 0 {
        return Ok(Status::Approved);
    }
    Ok(Status::Pending)
}

/// Tells staff who may moderate comments: a notice, and an email to those who want one.
async fn notify(page: &Page, comment: &Comment) -> laravel::Result<()> {
    let admin_url = laravel::config()
        .section::<cms_kernel::config::cms::Cms>()
        .admin_url
        .clone()
        .unwrap_or_default();
    let locale = cms_kernel::support::i18n::locales().content_default();
    let pending = comment.has_status(Status::Pending);
    let queue = format!("/admin/comments?status={}", comment.status);

    notices::send(
        Notice::new(
            NEW_COMMENT,
            Audience::Permission(MODERATE),
            match pending {
                true => "New comment on “:title” waits for approval",
                false => "New comment on “:title”",
            },
        )
        .with("title", &page.title)
        .link(&queue)
        .by(comment.user_id),
    )
    .await;

    for moderator in notices::recipients(&Audience::Permission(MODERATE), comment.user_id).await? {
        if !notices::wants(&moderator, NEW_COMMENT, Channel::Mail).await? {
            continue;
        }
        mail::to(moderator.email.as_str())
            .queue(NewCommentEmail {
                page_title: page.title.clone(),
                name: comment.name.clone(),
                email: comment.email.clone(),
                html: comment.view().html,
                pending,
                url: format!("{}{queue}", admin_url.trim_end_matches('/')),
                locale: moderator.locale.clone().unwrap_or_else(|| locale.clone()),
            })
            .await?;
    }
    Ok(())
}
