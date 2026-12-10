//! A newsletter. Visitors sign up at `/newsletter` (or from a ```` ```newsletter ```` block) and
//! confirm by email (double opt-in); each email has a one-click unsubscribe link. Staff with
//! `newsletter.manage` write campaigns in Markdown under Admin → Newsletter, preview and test them,
//! and send them to confirmed subscribers in a language, in rate-limited batches on the queue.
//! Importing and exporting subscribers needs `newsletter.export` as well. Nothing is tracked
//! beyond sent, failed and unsubscribed counts. See docs/modules.md.
//! Off with `NEWSLETTER_ENABLED=false`, removed with `npm run module:remove newsletter`.

pub mod admin;
pub mod delivery;
pub mod mail;
pub mod models;
pub mod site;
pub mod tools;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::http::middleware::{PreventRequestForgery, Throttle};
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::http::precognition::precognitive;
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{Block, Fields, Module, SectionFuture, Task, escape};
use cms_kernel::support::i18n::{self, Bundle};

pub static MODULE: Newsletter = Newsletter;

pub struct Newsletter;

/// Subscribers and campaigns in the admin; grant it in Admin → Roles (admins hold it already).
pub const MANAGE: Permission = Permission::Module("newsletter.manage");
/// Importing and exporting the subscriber list, on top of `newsletter.manage`.
pub const EXPORT: Permission = Permission::Module("newsletter.export");

#[derive(Debug, Clone, Section)]
pub struct NewsletterConfig {
    /// Whether the module's pages are served.
    #[env("NEWSLETTER_ENABLED", default = true)]
    pub enabled: bool,
    /// Campaign emails sent per minute: each batch sends this many, then waits a minute.
    #[env("NEWSLETTER_PER_MINUTE", default = 60)]
    pub per_minute: u32,
}

/// The ```` ```newsletter ```` block: a card linking to the sign-up page, so it works without
/// JavaScript and the page stays cacheable.
const BLOCKS: &[Block] = &[Block {
    kind: "newsletter",
    render: render_block,
    classes: &[
        ("div", &["newsletter-block"]),
        ("p", &["newsletter-block-text"]),
        ("a", &["newsletter-button"]),
    ],
}];

/// ````markdown
/// ```newsletter
/// text: Get one email a month with what's new.
/// button: Subscribe
/// ```
/// ````
fn render_block(source: &str) -> String {
    let fields = Fields::parse(source);
    let text = fields
        .get("text")
        .map(|text| format!(r#"<p class="newsletter-block-text">{}</p>"#, escape(text)))
        .unwrap_or_default();
    let button = fields
        .get("button")
        .map(str::to_owned)
        .unwrap_or_else(|| i18n::trans("Subscribe to the newsletter"));

    format!(
        r#"<div class="not-prose cms-block newsletter-block">{text}<p class="newsletter-block-text"><a class="newsletter-button" href="/newsletter?source=block">{}</a></p></div>"#,
        escape(&button)
    )
}

impl Module for Newsletter {
    fn site_scoped(&self) -> &'static [cms_kernel::support::sites::Scoped] {
        use cms_kernel::support::sites::Scoped;
        &[
            Scoped::Site("subscriber", "newsletter_subscribers"),
            Scoped::Site("campaign", "newsletter_campaigns"),
        ]
    }

    fn name(&self) -> &'static str {
        "newsletter"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<NewsletterConfig>().enabled
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route.get("/newsletter", site::create);
            route
                .post("/newsletter/subscriptions", site::store)
                .middleware(Throttle::per_minute(5).bucket("newsletter"));
            // Opening the link only asks; a click confirms, so mail scanners that open links can't
            // confirm an address someone else signed up.
            route.get("/newsletter/confirm/{token}", site::confirm_form);
            route
                .post("/newsletter/confirm/{token}", site::confirm)
                .middleware(Throttle::per_minute(10).bucket("newsletter-confirm"));
            route.get("/newsletter/unsubscribe/{token}", site::unsubscribe_form);
            // Mail apps send the one-click unsubscribe (RFC 8058) without a session or CSRF token;
            // the secret token in the address is what proves it came from the email.
            route
                .post("/newsletter/unsubscribe/{token}", site::unsubscribe)
                .middleware(Throttle::per_minute(10).bucket("newsletter-unsubscribe"))
                .without_middleware::<PreventRequestForgery>();
        }
        if role.serves_admin() {
            route
                .prefix("/admin/newsletter")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(MANAGE),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::subscribers::index);
                    route.delete("/subscribers/{subscriber}", admin::subscribers::destroy);
                    route
                        .get("/subscribers/export", admin::transfers::export)
                        .middleware(require_permission(EXPORT));
                    route
                        .post("/subscribers/import", admin::transfers::import)
                        .middleware(require_permission(EXPORT));

                    route.get("/campaigns", admin::campaigns::index);
                    route.get("/campaigns/create", admin::campaigns::create);
                    route
                        .post("/campaigns", admin::campaigns::store)
                        .middleware(precognitive);
                    route.get("/campaigns/{campaign}", admin::campaigns::show);
                    route.get("/campaigns/{campaign}/edit", admin::campaigns::edit);
                    route
                        .put("/campaigns/{campaign}", admin::campaigns::update)
                        .middleware(precognitive);
                    route.delete("/campaigns/{campaign}", admin::campaigns::destroy);
                    route.post("/campaigns/{campaign}/test", admin::deliveries::test);
                    route.post("/campaigns/{campaign}/delivery", admin::deliveries::store);

                    // `npm run make:resource -- … --module=newsletter` adds admin routes above this line.
                });
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[
            (MANAGE, "Manage the newsletter"),
            (EXPORT, "Import and export newsletter subscribers"),
        ]
    }

    fn blocks(&self) -> &'static [Block] {
        BLOCKS
    }

    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show the module's entry.
    /// Their subscription, if their address is on the list; with several sites, one per site, as
    /// `sites` (the first is also the section itself, as before there were several).
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let subscriptions: Vec<_> = subscriptions(user)
                .await?
                .into_iter()
                .map(|subscriber| {
                    json!({
                        "site_id": subscriber.site_id,
                    "email": subscriber.email,
                    "status": subscriber.status,
                    "source": subscriber.source,
                    "locale": subscriber.locale,
                    "consented_at": subscriber.consented_at,
                    "confirmed_at": subscriber.confirmed_at,
                        "unsubscribed_at": subscriber.unsubscribed_at,
                    })
                })
                .collect();

            Ok(subscriptions.first().cloned().map(|mut first| {
                first["sites"] = json!(subscriptions);
                first
            }))
        })
    }

    /// Takes their address off every site's list.
    fn forget<'a>(&'a self, user: &'a User) -> Task<'a> {
        Box::pin(async move {
            if let Some(email) = user.verified_email() {
                models::Subscriber::query()
                    .filter(models::Subscriber::email.eq(email))
                    .delete()
                    .await?;
            }
            Ok(())
        })
    }

    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": laravel::config().section::<NewsletterConfig>().enabled })),
            Bundle::Site => None,
        }
    }
}

/// Good enough to catch typos; the mailer has the final say.
pub fn is_email(address: &str) -> bool {
    let Some((local, domain)) = address.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains('@')
        && !address.contains(char::is_whitespace)
        && address.len() <= 255
}

/// The account address's subscriptions on every site, once it's confirmed (see
/// `User::verified_email`): accounts are shared by the sites.
async fn subscriptions(user: &User) -> laravel::Result<Vec<models::Subscriber>> {
    match user.verified_email() {
        Some(email) => {
            models::Subscriber::query()
                .filter(models::Subscriber::email.eq(email))
                .order_by(models::Subscriber::site_id.asc())
                .get()
                .await
        }
        None => Ok(Vec::new()),
    }
}
