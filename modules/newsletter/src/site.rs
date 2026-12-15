//! Signing up on the site, confirming by email, and unsubscribing. Signing up never says whether
//! an address is already on the list, and a confirmed subscriber who signs up again just stays
//! confirmed. With single opt-in (Settings → Newsletter) a sign-up counts at once, except for an
//! address that unsubscribed, bounced or complained, which still gets a confirmation link.
//! Unsubscribing also puts the address on the email module's suppression list for the
//! newsletter; confirming again (new consent) takes it off.

use laravel::inertia::{self, Page, props};
use laravel::mail;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::delivery::confirm_url;
use crate::mail::ConfirmSubscriptionEmail;
use crate::models::{Campaign, Status, Subscriber, Tag};
use cms_kernel::events::{self, Person};
use cms_kernel::http::precognition::Form;
use cms_kernel::modules::settings as module_settings;
use cms_kernel::support::i18n;
use cms_kernel::support::{honeypot, seo, settings, turnstile};
use cms_module_email::models::{Kind, Suppression};
use cms_module_email::sending::address_hash;

#[laravel::input]
#[validate(anyone)]
pub struct NewSubscription {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    email: String,
    /// Where the visitor came from: `block` from a page's block, otherwise the sign-up page.
    #[serde(default)]
    #[validate(max_length(255))]
    source: Option<String>,
    /// A tag from the sign-up block; applied only if the site has a tag by that name.
    #[serde(default)]
    #[validate(max_length(60))]
    tag: Option<String>,
    #[serde(default)]
    website: Option<String>,
    #[serde(default)]
    form_token: Option<String>,
    #[serde(default)]
    captcha: Option<String>,
}

#[laravel::query]
pub struct Source {
    source: Option<String>,
    tag: Option<String>,
}

#[laravel::query]
pub struct FromCampaign {
    campaign: Option<u64>,
}

pub async fn create(Query(query): Query<Source>) -> laravel::Result<Page> {
    seo::describe(&i18n::trans("Newsletter"), None).await?;

    Ok(inertia::render(
        "newsletter/Show",
        props! {
            "source" => source(query.source.as_deref()),
            "tag" => query.tag.map(|tag| tag.chars().take(60).collect::<String>()),
            "honeypot" => honeypot::issue()?,
            "turnstile" => turnstile::site_key(),
        },
    ))
}

pub async fn store(Form(input): Form<NewSubscription>) -> laravel::Result<Redirect> {
    if !honeypot::passes(input.website.as_deref(), input.form_token.as_deref()) {
        invalid!(form_token => "We couldn't send your message. Please reload the page and try again.");
    }
    if !turnstile::passes(input.captcha.as_deref()).await {
        invalid!(captcha => "Please complete the check that you're not a robot.");
    }
    // Past the limit an address gets no more links, and its pending link stays as it was.
    if !honeypot::may_email("newsletter", &input.email).await? {
        inertia::flash("toast", "Almost done: check your inbox for the confirmation link.")?;
        return Ok(Redirect::back());
    }

    let now = laravel::now().timestamp();
    let locale = i18n::current();
    let source = source(input.source.as_deref());
    // Someone who unsubscribed, bounced or complained is only taken back on their own say-so.
    let suppressed = Suppression::blocks(&address_hash(&input.email), Kind::Marketing, "newsletter")
        .await?
        .is_some();
    let opt_in = if suppressed { "double" } else { opt_in().await? };

    let subscriber = match Subscriber::on_site()
        .filter(Subscriber::email.eq(input.email.as_str()))
        .first()
        .await?
    {
        Some(subscriber) if subscriber.has_status(Status::Confirmed) => None,
        // Asking again (or again after unsubscribing) renews the consent record and sends a new link.
        Some(mut subscriber) => {
            update!(subscriber {
                status: Status::Pending.as_str(),
                token: Subscriber::new_token(),
                locale: locale.as_str(),
                source: source.as_str(),
                opt_in,
                consented_at: now,
                unsubscribed_at: None,
            })
            .await?;
            Some(subscriber)
        }
        None => Some(
            create!(Subscriber {
                email: &input.email,
                locale: locale.as_str(),
                status: Status::Pending.as_str(),
                token: Subscriber::new_token(),
                source: source.as_str(),
                opt_in,
                consented_at: now,
            })
            .await?,
        ),
    };

    if let Some(name) = input.tag.as_deref().map(str::trim).filter(|name| !name.is_empty())
        && Tag::on_site().filter(Tag::name.eq(name)).count().await? > 0
        && let Some(tagged) = Subscriber::on_site()
            .filter(Subscriber::email.eq(input.email.as_str()))
            .first()
            .await?
    {
        Tag::add(&tagged, &[name.to_owned()]).await?;
    }

    match subscriber {
        Some(mut subscriber) if opt_in == SINGLE => mark_confirmed(&mut subscriber).await?,
        Some(subscriber) => ask_to_confirm(&subscriber).await?,
        None => {}
    }

    inertia::flash(
        "toast",
        match opt_in == SINGLE {
            // The same answer when an earlier unsubscribe means a confirmation link went out instead.
            true => "Thanks for signing up. If the address needs confirming, we've emailed a link.",
            false => "Almost done: check your inbox for the confirmation link.",
        },
    )?;

    Ok(Redirect::back())
}

/// The page the confirmation email links to: a button for a pending sign-up, otherwise where it
/// stands. Confirming takes the click, so link scanners in mail filters can't.
pub async fn confirm_form(Params(token): Params<String>) -> laravel::Result<Page> {
    match find(&token).await? {
        Some(subscriber) if subscriber.has_status(Status::Pending) => {
            seo::describe(&i18n::trans("Newsletter"), None).await?;
            Ok(inertia::render("newsletter/Confirm", props! { token }))
        }
        Some(subscriber) if subscriber.has_status(Status::Confirmed) => status_page("You're subscribed. Thanks!").await,
        _ => status_page("This link doesn't work anymore. Sign up again to get a new one.").await,
    }
}

pub async fn confirm(Params(token): Params<String>) -> laravel::Result<Redirect> {
    if let Some(mut subscriber) = find(&token).await?
        && subscriber.has_status(Status::Pending)
    {
        mark_confirmed(&mut subscriber).await?;
    }

    Ok(Redirect::to(format!("/newsletter/confirm/{token}")))
}

const SINGLE: &str = "single";

/// How the site takes sign-ups, as chosen under Settings → Newsletter: `double` or `single`.
pub(crate) async fn opt_in() -> laravel::Result<&'static str> {
    let settings = module_settings::of("newsletter".to_owned()).await?;
    Ok(match settings.text("opt_in") {
        SINGLE => SINGLE,
        _ => "double",
    })
}

/// Emails `subscriber` the link that confirms their sign-up. An address that bounced hard or marked
/// the site's email as spam gets none; whoever signed up sees the same answer, so it doesn't tell
/// whether the address is listed.
pub(crate) async fn ask_to_confirm(subscriber: &Subscriber) -> laravel::Result<()> {
    if Suppression::blocks(&address_hash(&subscriber.email), Kind::Transactional, "newsletter")
        .await?
        .is_some()
    {
        return Ok(());
    }
    let site = settings::current().await?;
    mail::to(subscriber.email.as_str())
        .queue(ConfirmSubscriptionEmail {
            url: confirm_url(subscriber.site_id, &subscriber.token).await?,
            site_name: site.site_name.clone(),
            locale: subscriber.locale.clone(),
        })
        .await
}

/// Confirms `subscriber`. Confirming is consent again, so an earlier unsubscribe no longer stands;
/// bounces and spam complaints do.
pub(crate) async fn mark_confirmed(subscriber: &mut Subscriber) -> laravel::Result<()> {
    update!(subscriber {
        status: Status::Confirmed.as_str(),
        confirmed_at: Some(laravel::now().timestamp()),
        unsubscribed_at: None,
    })
    .await?;
    Suppression::on_site()
        .filter(Suppression::address_hash.eq(address_hash(&subscriber.email)))
        .filter(Suppression::reason.eq("unsubscribed"))
        .filter(Suppression::scope.is_in(["source:newsletter", "marketing"]))
        .delete()
        .await?;
    announce("newsletter.confirmed", subscriber).await
}

/// Unsubscribes `subscriber`, and keeps the site's newsletter from the address from now on.
pub(crate) async fn mark_unsubscribed(subscriber: &mut Subscriber) -> laravel::Result<()> {
    update!(subscriber {
        status: Status::Unsubscribed.as_str(),
        unsubscribed_at: Some(laravel::now().timestamp()),
    })
    .await?;
    Suppression::add(
        &address_hash(&subscriber.email),
        "source:newsletter",
        "unsubscribed",
        "newsletter",
    )
    .await?;
    announce("newsletter.unsubscribed", subscriber).await
}

/// For plugins that hear `name` (with the `people` capability): the subscriber as a person token,
/// their language and tags.
async fn announce(name: &'static str, subscriber: &Subscriber) -> laravel::Result<()> {
    events::announce(
        name,
        json!({
            "id": subscriber.id,
            "locale": subscriber.locale,
            "tags": Tag::names_of(subscriber).await?,
        }),
        vec![("subscriber", Person::Address(subscriber.email.clone()))],
    )
    .await;
    Ok(())
}

/// The page a footer link opens: unsubscribing takes a click, so link scanners can't do it.
pub async fn unsubscribe_form(
    Params(token): Params<String>,
    Query(query): Query<FromCampaign>,
) -> laravel::Result<Page> {
    seo::describe(&i18n::trans("Unsubscribe"), None).await?;
    let subscribed = find(&token)
        .await?
        .is_some_and(|subscriber| !subscriber.has_status(Status::Unsubscribed));

    Ok(inertia::render(
        "newsletter/Unsubscribe",
        props! { token, "campaign" => query.campaign, subscribed },
    ))
}

/// Also the one-click unsubscribe mail apps send (`List-Unsubscribe-Post`), so it answers the
/// same whether or not the token is known.
pub async fn unsubscribe(
    Params(token): Params<String>,
    Query(query): Query<FromCampaign>,
) -> laravel::Result<Redirect> {
    if let Some(mut subscriber) = find(&token).await?
        && !subscriber.has_status(Status::Unsubscribed)
    {
        mark_unsubscribed(&mut subscriber).await?;

        // The id comes from the link, so it only counts for a campaign that reached this subscriber.
        if let Some(id) = query.campaign
            && let Some(mut campaign) = Campaign::on_site().filter(Campaign::id.eq(id)).first().await?
            && campaign.reached(&subscriber)
        {
            update!(campaign {
                unsubscribed_count: campaign.unsubscribed_count + 1
            })
            .await?;
        }
    }

    inertia::flash("toast", "You're unsubscribed. You won't get the newsletter anymore.")?;

    Ok(Redirect::to(format!("/newsletter/unsubscribe/{token}")))
}

async fn find(token: &str) -> laravel::Result<Option<Subscriber>> {
    if token.len() > 64 {
        return Ok(None);
    }
    Subscriber::on_site().filter(Subscriber::token.eq(token)).first().await
}

async fn status_page(message: &str) -> laravel::Result<Page> {
    seo::describe(&i18n::trans("Newsletter"), None).await?;

    Ok(inertia::render(
        "newsletter/Status",
        props! { "message" => i18n::trans(message) },
    ))
}

/// The consent record's source: a block on a page, or the sign-up page itself.
fn source(given: Option<&str>) -> String {
    match given {
        Some("block") => "block".to_owned(),
        _ => "/newsletter".to_owned(),
    }
}
