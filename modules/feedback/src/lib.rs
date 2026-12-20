//! Feedback (docs/features/feedback.md): "Was this helpful?" under pages of the types chosen in its
//! settings, and a `poll` block whose results update live. One answer and one vote per poll a day
//! for each visitor, or once for an account, without a cookie. Staff who can see pages read the
//! answers and results under Admin → Feedback. Off with `FEEDBACK_ENABLED=false`, removed with
//! `npm run module:remove feedback`.

pub mod admin;
pub mod models;
pub mod polls;
pub mod site;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{AccountHooks, Extensions, Module, SectionFuture, SeedHooks, Setting, Task, settings};
use cms_kernel::support::i18n::Bundle;
use cms_kernel::support::{honeypot, turnstile};
use cms_module_pages::hooks::{Block, BlockType, PageHooks, fields as page_fields};
use cms_module_pages::models::Page;
use cms_module_pages::support::content_types;

use crate::models::{Answer, Vote};

pub static MODULE: Feedback = Feedback;

pub struct Feedback;

const SETTINGS: &[Setting] = &[
    Setting::toggle("post", "Ask on posts").default("1"),
    Setting::toggle("page", "Ask on pages"),
];

const PAGE_FIELDS: &[Setting] = &[Setting::choice(
    "feedback",
    "Was this helpful?",
    &[
        ("type", "As set for this content type"),
        ("on", "Ask"),
        ("off", "Don’t ask"),
    ],
)];

#[derive(Debug, Clone, Section)]
pub struct FeedbackConfig {
    /// Whether answers and votes are taken and Admin → Feedback is served.
    #[env("FEEDBACK_ENABLED", default = true)]
    pub enabled: bool,
}

/// Whether `page` asks "Was this helpful?": it's live, and its own switch or its type's setting
/// says so.
pub async fn asks(page: &Page) -> laravel::Result<bool> {
    if !page.is_live() {
        return Ok(false);
    }
    let fields = page_fields::of(page.id, "feedback").await?;
    Ok(match fields.text("feedback") {
        "on" => true,
        "off" => false,
        _ => {
            let kind = content_types::of(page).key;
            SETTINGS.iter().any(|setting| setting.key == kind)
                && settings::of("feedback".to_owned()).await?.toggle(kind)
        }
    })
}

impl Module for Feedback {
    fn name(&self) -> &'static str {
        "feedback"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<FeedbackConfig>().enabled
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn AccountHooks>(self);
        extensions.add::<dyn SeedHooks>(self);
        extensions.add::<dyn PageHooks>(self);
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route.prefix("/feedback/pages/{page}").group(|route| {
                route
                    .get("/", site::state)
                    .middleware(Throttle::per_minute(60).bucket("feedback-state"));
                route
                    .post("/answers", site::answer)
                    .middleware(Throttle::per_minute(10).bucket("feedback-answers"));
                route
                    .post("/polls/{poll}/votes", site::vote)
                    .middleware(Throttle::per_minute(20).bucket("feedback-votes"));
            });
        }
        if role.serves_admin() {
            // The same guards as the core's admin pages; the answers belong to pages.
            route
                .prefix("/admin/feedback")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(cms_module_pages::permissions::PAGES_VIEW),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::index);
                });
        }
    }

    fn settings(&self) -> &'static [Setting] {
        SETTINGS
    }

    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show the module's entry.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": laravel::config().section::<FeedbackConfig>().enabled })),
            Bundle::Site => None,
        }
    }
}

impl AccountHooks for Feedback {
    /// What the person answered and voted with their account.
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let answers = Answer::query().filter(Answer::user_id.eq(user.id)).get().await?;
            let votes = Vote::query().filter(Vote::user_id.eq(user.id)).get().await?;
            if answers.is_empty() && votes.is_empty() {
                return Ok(None);
            }
            Ok(Some(json!({
                "answers": answers.iter().map(|answer| json!({
                    "page_id": answer.page_id,
                    "helpful": answer.helpful,
                    "comment": answer.comment,
                    "at": answer.created_at.to_string(),
                })).collect::<Vec<_>>(),
                "votes": votes.iter().map(|vote| json!({
                    "page_id": vote.page_id,
                    "poll": vote.poll,
                    "choices": vote.chosen(),
                    "at": vote.created_at.to_string(),
                })).collect::<Vec<_>>(),
            })))
        })
    }

    /// Their answers and votes go; the counts lose them too.
    fn forget<'a>(&'a self, user: &'a User) -> Task<'a> {
        Box::pin(async move {
            Answer::query().filter(Answer::user_id.eq(user.id)).delete().await?;
            Vote::query().filter(Vote::user_id.eq(user.id)).delete().await?;
            Ok(())
        })
    }
}

impl SeedHooks for Feedback {
    fn demo(&self) -> Task<'_> {
        Box::pin(demo())
    }
}

impl PageHooks for Feedback {
    fn page_fields(&self) -> &'static [Setting] {
        PAGE_FIELDS
    }

    fn blocks(&self) -> &'static [Block] {
        polls::BLOCKS
    }

    fn block_types(&self) -> Vec<BlockType> {
        polls::block_types()
    }

    /// The question under the page, and the page's polls, for resources/js/site/PageSection.vue.
    /// What this visitor already sent comes from `site::state`, since it depends on who's asking.
    fn page_section<'a>(&'a self, page: &'a Page) -> SectionFuture<'a> {
        Box::pin(async move {
            let polls = polls::in_body(&page.body);
            let asks = asks(page).await?;
            if !asks && polls.is_empty() {
                return Ok(None);
            }
            Ok(Some(json!({
                "pageId": page.id,
                "asks": asks,
                "polls": polls,
                "honeypot": honeypot::issue()?,
                "turnstile": turnstile::site_key(),
            })))
        })
    }
}

const DEMO_BODY: &str =
    "Tell us what you'd like to read next. You can vote once a day, and the results update as others vote.

```poll
question: What should we write about next?
choices: Recipes | Events nearby | Behind the scenes
key: next-topic
```

```poll
question: Which days suit you for a tasting evening?
choices: Monday | Wednesday | Friday
multiple: yes
results: staff
key: tasting-days
```
";

/// A page with two polls that asks "Was this helpful?", with a few votes and answers, so the site
/// and Admin → Feedback have something to show.
async fn demo() -> laravel::Result<()> {
    use cms_module_pages::models::PageStatus;
    use laravel::db::{self, values};
    use laravel::model::create;

    let Some(admin) = User::first_where(User::email.eq("demo-admin@example.test")).await? else {
        return Ok(());
    };
    let page = create!(Page {
        author_id: admin.id,
        title: "Have your say",
        slug: "have-your-say",
        excerpt: "Two polls, and a question under the page.",
        body: DEMO_BODY,
        status: PageStatus::Published,
        published_at: laravel::now(),
    })
    .await?;
    db::table("page_fields")
        .insert(values! { page_id: page.id, module: "feedback", key: "feedback", value: "on" })
        .await?;

    for (voter, poll, choices) in [
        ("demo-1", "next-topic", "[0]"),
        ("demo-2", "next-topic", "[2]"),
        ("demo-3", "next-topic", "[0]"),
        ("demo-1", "tasting-days", "[1,2]"),
        ("demo-2", "tasting-days", "[2]"),
    ] {
        create!(Vote {
            site_id: page.site_id,
            page_id: page.id,
            poll: poll,
            choices: choices,
            voter: voter
        })
        .await?;
    }
    for (voter, helpful, comment) in [
        ("demo-1", true, None),
        ("demo-2", false, Some("I couldn’t find when the polls close.")),
        ("demo-3", true, Some("Fun idea, more of these please.")),
    ] {
        create!(Answer {
            site_id: page.site_id,
            page_id: page.id,
            helpful: helpful,
            comment: comment.map(str::to_owned),
            locale: "en",
            voter: voter,
        })
        .await?;
    }
    Ok(())
}
