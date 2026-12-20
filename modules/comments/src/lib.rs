//! Comments under posts and pages. Settings choose the content types that take comments (posts by
//! default), whether guests may comment with a name and email, and whether returning commenters are
//! approved automatically; each page can override its type in the page form. Everything else waits
//! in a moderation queue under Admin → Comments for staff with `comments.moderate`, who also get an
//! email for each new comment. Approved comments appear live on the page. Bots are kept out by the
//! honeypot, Turnstile when it's set up, and a rate limit. See docs/content.md.
//! Off with `COMMENTS_ENABLED=false`, removed with `npm run module:remove comments`.

pub mod admin;
pub mod exports;
pub mod mail;
pub mod markdown;
pub mod models;
mod profile;
mod reports;
pub mod site;
pub mod tools;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::event::Event;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Comment, CommentView};
use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::exports::Export;
use cms_kernel::modules::{AccountHooks, Extensions, Module, SectionFuture, SeedHooks, Setting, Task, settings};
use cms_kernel::support::i18n::Bundle;
use cms_kernel::support::{honeypot, turnstile};
use cms_module_pages::hooks::{PageHooks, fields as page_fields};
use cms_module_pages::models::Page;
use cms_module_pages::support::content_types;

pub static MODULE: Comments = Comments;

pub struct Comments;

/// The moderation queue, and the email about each new comment.
pub const MODERATE: Permission = Permission::Module("comments.moderate");

/// A new comment, for the moderators. The module emails it itself, with the comment in it.
pub const NEW_COMMENT: &str = "comments.new";
pub const ON_MINE: &str = "comments.on_mine";

const NOTICES: &[cms_kernel::notices::Kind] = &[
    cms_kernel::notices::Kind::new(NEW_COMMENT, "A new comment to moderate").own_mail(),
    cms_kernel::notices::Kind::new(ON_MINE, "A comment on something I wrote")
        .defaults(&[cms_kernel::notices::Channel::InApp]),
];

/// `post` and `page` are content type keys: whether that type's items take comments.
const SETTINGS: &[Setting] = &[
    Setting::toggle("post", "Comments on posts").default("1"),
    Setting::toggle("page", "Comments on pages"),
    Setting::choice(
        "guests",
        "Who may comment",
        &[
            ("allowed", "Everyone: guests give a name and email"),
            ("signed_in", "Only signed-in people"),
        ],
    ),
    Setting::choice(
        "approval",
        "Approval",
        &[
            ("returning", "Approve people whose comments were approved before"),
            ("all", "Hold every comment for a moderator"),
        ],
    ),
];

const PAGE_FIELDS: &[Setting] = &[Setting::choice(
    "comments",
    "Comments",
    &[("type", "As set for this content type"), ("on", "On"), ("off", "Off")],
)];

#[derive(Debug, Clone, Section)]
pub struct CommentsConfig {
    /// Whether comments are shown and taken.
    #[env("COMMENTS_ENABLED", default = true)]
    pub enabled: bool,
}

/// An approved comment, for everyone reading the page (a public channel, like the page itself).
#[derive(Event)]
#[event(broadcast(public = "comments.{page_id}", immediately))]
pub struct CommentPublished {
    pub page_id: u64,
    pub comment: CommentView,
}

/// Whether `page` takes comments: it's live, and its own switch or its type's setting says so.
pub async fn open(page: &Page) -> laravel::Result<bool> {
    if !page.is_live() {
        return Ok(false);
    }
    let fields = page_fields::of(page.id, "comments").await?;
    Ok(match fields.text("comments") {
        "on" => true,
        "off" => false,
        _ => {
            let kind = content_types::of(page).key;
            SETTINGS.iter().any(|setting| setting.key == kind)
                && settings::of("comments".to_owned()).await?.toggle(kind)
        }
    })
}

pub async fn guests_allowed() -> laravel::Result<bool> {
    Ok(settings::of("comments".to_owned()).await?.text("guests") != "signed_in")
}

impl Module for Comments {
    fn name(&self) -> &'static str {
        "comments"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<CommentsConfig>().enabled
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn AccountHooks>(self);
        extensions.add::<dyn SeedHooks>(self);
        extensions.add::<dyn PageHooks>(self);
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    /// Members may report comments; the reports module takes the reports, when it runs.
    fn reportable(&self) -> Option<&'static dyn cms_kernel::modules::Reportable> {
        Some(&reports::Comments)
    }

    /// Their latest approved comments, on their public profile.
    fn profile_section<'a>(&'a self, user: &'a User) -> cms_kernel::modules::ProfileSectionFuture<'a> {
        Box::pin(profile::section(user))
    }

    fn notices(&self) -> &'static [cms_kernel::notices::Kind] {
        NOTICES
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route
                .post("/comments", site::store)
                .middleware(Throttle::per_minute(5).bucket("comments"));
        }
        if role.serves_admin() {
            route
                .prefix("/admin/comments")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(MODERATE),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::index);
                    route.put("/{comment}", admin::update);
                    route.delete("/{comment}", admin::destroy);

                    // `npm run make:resource -- … --module=comments` adds admin routes above this line.
                });
        }
    }

    fn exports(&self) -> &'static [Export] {
        &[Export {
            key: "comments",
            label: "Comments",
            permission: MODERATE,
            table: |request, _user| Box::pin(exports::table(request)),
        }]
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(MODERATE, "Moderate comments")]
    }

    fn settings(&self) -> &'static [Setting] {
        SETTINGS
    }

    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show the module's entry.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": laravel::config().section::<CommentsConfig>().enabled })),
            Bundle::Site => None,
        }
    }
}

impl AccountHooks for Comments {
    /// The approved comments under a page that takes them, as a thread, and what the form needs.
    /// Their comments, signed in or as a guest with the same address.
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let comments = written_by(user).await?;
            if comments.is_empty() {
                return Ok(None);
            }
            Ok(Some(json!(
                comments
                    .iter()
                    .map(|comment| json!({
                        "page_id": comment.page_id,
                        "name": comment.name,
                        "email": comment.email,
                        "body": comment.body,
                        "status": comment.status,
                        "created_at": comment.created_at,
                    }))
                    .collect::<Vec<_>>()
            )))
        })
    }

    /// Deletes their comments; replies to them go too, as when staff delete a comment.
    fn forget<'a>(&'a self, user: &'a User) -> Task<'a> {
        Box::pin(async move {
            for comment in written_by(user).await? {
                comment.delete().await?;
            }
            Ok(())
        })
    }
}

impl SeedHooks for Comments {
    /// Approved, waiting and spam comments, with a reply, on the showcase's posts.
    fn showcase(&self) -> Task<'_> {
        Box::pin(async move {
            let posts = Page::on_site()
                .filter(Page::content_type.eq("post"))
                .order_by(Page::id)
                .limit(3)
                .get()
                .await?;
            let comments = [
                ("Mina Sato", "approved", "This is exactly what we needed. *Thank you!*"),
                ("Tom Okafor", "approved", "How long did the move take?"),
                (
                    "Lena Novak",
                    "pending",
                    "Could you write about the image cropping next?",
                ),
                ("Spam Bot", "spam", "Cheap watches at example.invalid"),
            ];
            for (index, post) in posts.iter().enumerate() {
                for (name, status, body) in comments.iter().skip(index) {
                    let email = format!("{}@example.test", name.to_lowercase().replace(' ', "."));
                    let comment = laravel::model::create!(Comment {
                        page_id: post.id,
                        name: *name,
                        email: email.as_str(),
                        body: *body,
                        status: *status,
                        locale: "en",
                        approved_at: (*status == "approved").then(laravel::now),
                    })
                    .await?;
                    if *status == "approved" && index == 0 {
                        laravel::model::create!(Comment {
                            page_id: post.id,
                            parent_id: comment.id,
                            name: "Ada Admin",
                            email: "demo-admin@example.test",
                            body: "About two weeks, most of it testing.",
                            status: "approved",
                            locale: "en",
                            approved_at: laravel::now(),
                        })
                        .await?;
                    }
                }
            }
            Ok(())
        })
    }
}

impl PageHooks for Comments {
    fn page_fields(&self) -> &'static [Setting] {
        PAGE_FIELDS
    }

    fn page_section<'a>(&'a self, page: &'a Page) -> SectionFuture<'a> {
        Box::pin(async move {
            if !open(page).await? {
                return Ok(None);
            }
            Ok(Some(json!({
                "pageId": page.id,
                "comments": site::thread(page.id).await?,
                "guests": guests_allowed().await?,
                "honeypot": honeypot::issue()?,
                "turnstile": turnstile::site_key(),
            })))
        })
    }
}

/// The comments `user` wrote: signed in, or as a guest with their address once it's confirmed.
async fn written_by(user: &User) -> laravel::Result<Vec<Comment>> {
    let mut comments = Comment::query().filter(Comment::user_id.eq(user.id)).get().await?;
    let Some(email) = user.verified_email() else {
        return Ok(comments);
    };
    for comment in Comment::query().filter(Comment::email.eq(email)).get().await? {
        if !comments.iter().any(|kept| kept.id == comment.id) {
            comments.push(comment);
        }
    }
    Ok(comments)
}
