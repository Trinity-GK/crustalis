//! Campaigns: written in Markdown into one of the email module's marketing templates (or as a whole
//! MJML document, `format: mjml`), for an
//! audience, previewed in each of its languages, then tested and sent or scheduled (see
//! `deliveries`). Only drafts can be edited or deleted.

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::delivery::{self, Counts, STOPS_AFTER, recipients, values};
use crate::models::{Audience, Campaign, SavedAudience, Subscriber, Tag};
use cms_kernel::http::precognition;
use cms_kernel::models::User;
use cms_kernel::support::i18n;
use cms_kernel::support::sender_domains::{self, DomainCheck};
use cms_module_email::models::{Kind, Template, Tracking};
use cms_module_email::{mjml, sending, starters, style};

/// Where subscribers can have signed up, for narrowing an audience.
pub const SOURCES: [(&str, &str); 4] = [
    ("/newsletter", "The sign-up page"),
    ("block", "A sign-up block on a page"),
    ("import", "Imported"),
    ("account", "Their account"),
];

#[laravel::input]
#[validate(authenticated)]
pub struct CampaignInput {
    #[validate(required, max_length(200))]
    pub(crate) subject: String,
    #[validate(required, max_length(100000))]
    pub(crate) body: String,
    /// A language code to send only to subscribers in it; empty for everyone.
    #[serde(default)]
    #[validate(max_length(16))]
    pub(crate) locale: Option<String>,
    /// The key of a marketing template; empty for the `newsletter` starter template.
    #[serde(default)]
    #[validate(max_length(80))]
    pub(crate) template: Option<String>,
    #[serde(default)]
    pub(crate) audience: Option<Audience>,
    /// `off`, `counts` or `person`; never more than the site allows. Empty for the site's setting.
    #[serde(default)]
    #[validate(max_length(10))]
    pub(crate) tracking: Option<String>,
    #[serde(default)]
    pub(crate) utm: Option<bool>,
    /// `markdown` (the default) or `mjml`, when the body is the whole email.
    #[serde(default)]
    #[validate(max_length(10))]
    pub(crate) format: Option<String>,
}

pub async fn index() -> laravel::Result<Page> {
    let campaigns = Campaign::on_site()
        .order_by(Campaign::id.desc())
        .paginate(20)
        .await?
        .with_query_string();

    Ok(inertia::render("admin/newsletter/Campaigns", props! { campaigns }))
}

pub async fn create() -> laravel::Result<Page> {
    form(None).await
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    precognition::Form(input): precognition::Form<CampaignInput>,
) -> laravel::Result<Redirect> {
    let campaign = draft(&user, &input).await?;
    inertia::flash("toast", "Campaign saved.")?;

    Ok(redirect!(show, &campaign))
}

/// Saves a new draft campaign from `input`, which has passed its rules, and records who wrote it.
pub(crate) async fn draft(user: &User, input: &CampaignInput) -> laravel::Result<Campaign> {
    let choices = choices(input).await?;
    let campaign = create!(Campaign {
        subject: input.subject.trim(),
        body: input.body.as_str(),
        locale: choices.locale,
        template_key: Some(choices.template),
        audience: choices.audience,
        tracking: choices.tracking,
        utm: choices.utm,
        format: choices.format,
        status: "draft",
    })
    .await?;

    super::record(
        user,
        "newsletter.campaign_created",
        format!("Created campaign “{}”", campaign.subject),
        Some(("newsletter_campaign", campaign.id)),
    )
    .await;

    Ok(campaign)
}

/// The preview in each language of the audience, as subscribers will see it, with the send, test
/// and pause buttons, and the counts so far.
pub async fn show(campaign: Campaign) -> laravel::Result<Page> {
    let html = delivery::content(&campaign);
    let audience = match campaign.is_draft() || campaign.status == "scheduled" {
        true => recipients(&campaign).count().await?,
        false => u64::try_from(campaign.recipients).unwrap_or_default(),
    };
    let counts = Counts::of(&campaign).await?;
    let email = cms_kernel::modules::settings::of("email".to_owned()).await?;
    let sender = Some(email.text("from_address").trim())
        .filter(|address| cms_module_email::is_email(address))
        .unwrap_or_default()
        .to_owned();
    let sendable = matches!(campaign.status.as_str(), "draft" | "scheduled" | "paused");
    let template = match &campaign.template_key {
        Some(key) => {
            Template::on_site()
                .filter(Template::key.eq(key.as_str()))
                .first()
                .await?
        }
        None => None,
    };

    Ok(inertia::render(
        "admin/newsletter/Preview",
        props! {
            "previews" => previews(&campaign, &html, template.as_ref()).await?,
            "template" => template.map(|template| template.name),
            "tags" => tag_names(&campaign.audience_filter()).await?,
            "filter" => campaign.audience_filter(),
            campaign,
            html,
            audience,
            counts,
            "stops" => json!({
                "after": STOPS_AFTER,
                "bounces": email.number("stop_bounces"),
                "complaints": email.number("stop_complaints"),
            }),
            "postalAddress" => !email.text("postal_address").trim().is_empty(),
            // DNS lookups: after the page is drawn, and only while the campaign can still be sent.
            "senderDomain" => inertia::defer(async move || sender_domain(sender, sendable).await).rescue(),
        },
    ))
}

/// The sender domain's DKIM and DMARC, which Gmail and Yahoo require of bulk senders.
async fn sender_domain(from: String, sendable: bool) -> laravel::Result<Option<DomainCheck>> {
    if !sendable {
        return Ok(None);
    }
    let (domain, provider) = sender_domains::main_sender(Some(&from)).await?;
    Ok(match domain {
        Some(domain) => Some(sender_domains::check(&domain, &provider).await),
        None => None,
    })
}

pub async fn edit(campaign: Campaign) -> laravel::Result<Page> {
    laravel::abort_unless(campaign.is_draft(), 404)?;
    form(Some(campaign)).await
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut campaign: Campaign,
    precognition::Form(input): precognition::Form<CampaignInput>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(campaign.is_draft(), 404)?;
    let choices = choices(&input).await?;
    update!(campaign {
        subject: input.subject.trim(),
        body: input.body.as_str(),
        locale: choices.locale,
        template_key: Some(choices.template),
        audience: choices.audience,
        tracking: choices.tracking,
        utm: choices.utm,
        format: choices.format,
    })
    .await?;

    super::record(
        &user,
        "newsletter.campaign_updated",
        format!("Saved campaign “{}”", campaign.subject),
        Some(("newsletter_campaign", campaign.id)),
    )
    .await;
    inertia::flash("toast", "Campaign saved.")?;

    Ok(redirect!(show, &campaign))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, campaign: Campaign) -> laravel::Result<Redirect> {
    laravel::abort_unless(campaign.is_draft(), 404)?;
    super::record(
        &user,
        "newsletter.campaign_deleted",
        format!("Deleted campaign “{}”", campaign.subject),
        Some(("newsletter_campaign", campaign.id)),
    )
    .await;
    campaign.delete().await?;
    inertia::flash("toast", "Campaign deleted.")?;

    Ok(redirect!(index))
}

/// The editor, with what a campaign can be written into and sent to.
async fn form(campaign: Option<Campaign>) -> laravel::Result<Page> {
    starters::ensure_for_site().await?;
    let site = Tracking::of_site().await?;
    let email = cms_kernel::modules::settings::of("email".to_owned()).await?;
    let templates: Vec<_> = Template::on_site()
        .order_by(Template::name.asc())
        .get()
        .await?
        .into_iter()
        .filter(|template| template.email_kind() == Kind::Marketing)
        .map(|template| json!({ "key": template.key, "name": template.name }))
        .collect();
    let tags = Tag::on_site().order_by(Tag::name.asc()).get().await?;
    let sources: Vec<_> = SOURCES
        .iter()
        .map(|(value, label)| json!({ "value": value, "label": i18n::trans(label) }))
        .collect();
    let tracking: Vec<&str> = Tracking::ALL
        .into_iter()
        .filter(|level| *level <= site)
        .map(Tracking::as_str)
        .collect();

    Ok(inertia::render(
        "admin/newsletter/Campaign",
        props! {
            "filter" => campaign.as_ref().map(Campaign::audience_filter).unwrap_or_default(),
            campaign,
            "languages" => locales(),
            templates,
            tags,
            sources,
            tracking,
            "defaults" => json!({ "tracking": site.as_str(), "utm": email.toggle("utm") }),
            "audiences" => saved_audiences().await?,
        },
    ))
}

/// What `input` chose, checked against the site.
struct Choices {
    locale: Option<String>,
    template: String,
    audience: String,
    tracking: String,
    utm: bool,
    format: &'static str,
}

async fn choices(input: &CampaignInput) -> laravel::Result<Choices> {
    let locale = locale(input)?;

    starters::ensure_for_site().await?;
    let template = input
        .template
        .as_deref()
        .map(str::trim)
        .filter(|key| !key.is_empty())
        .unwrap_or("newsletter");
    let Some(chosen) = Template::on_site()
        .filter(Template::key.eq(template))
        .first()
        .await?
        .filter(|template| template.email_kind() == Kind::Marketing)
    else {
        invalid!(template => "Choose one of the site's marketing email templates.");
    };
    let format = match input.format.as_deref().map(str::trim) {
        None | Some("" | "markdown") => "markdown",
        Some("mjml") => "mjml",
        Some(_) => invalid!(format => "Choose Markdown or MJML."),
    };
    match format {
        "mjml" => check_mjml(&input.body).await?,
        _ if !has_content(&chosen).await? => invalid!(
            template => "This template has no {{ content }} placeholder, so the campaign's text wouldn't show. Choose another, or write the campaign in MJML."
        ),
        _ => {}
    }

    let audience = checked_audience(input.audience.clone()).await?;

    let site = Tracking::of_site().await?;
    let tracking = match input
        .tracking
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        None => site,
        Some(value) => match Tracking::parse(value) {
            Some(tracking) => tracking.min(site),
            None => invalid!(tracking => "Choose how much to track."),
        },
    };
    let utm = match input.utm {
        Some(utm) => utm,
        None => cms_kernel::modules::settings::of("email".to_owned())
            .await?
            .toggle("utm"),
    };

    Ok(Choices {
        locale,
        template: template.to_owned(),
        audience: serde_json::to_string(&audience)?,
        tracking: tracking.as_str().to_owned(),
        utm,
        format,
    })
}

/// A campaign in MJML is the whole email: it has to compile, and to show the unsubscribe link.
async fn check_mjml(source: &str) -> laravel::Result<()> {
    if !mjml::variables(source).iter().any(|name| name == "unsubscribe_url") {
        invalid!(body => "Put {{ unsubscribe_url }} in the email: marketing email needs a working unsubscribe link.");
    }
    let style = style::current().await?;
    if let Err(problem) = cms_module_email::compiler::compile(&mjml::apply_style(source, &style)).await? {
        match problem.line {
            Some(line) => invalid!(body => format!("Line {line}: {}", problem.message)),
            None => invalid!(body => problem.message),
        }
    }
    Ok(())
}

/// Whether `template`, in the site's main language, has the `{{ content }}` a Markdown campaign
/// goes into.
async fn has_content(template: &Template) -> laravel::Result<bool> {
    Ok(match template.for_locale(&i18n::locales().content_default()).await? {
        Some(version) => mjml::variables(&version.mjml).iter().any(|name| name == "content"),
        None => true,
    })
}

/// The campaign in its template, in each language its audience has, with sample values.
async fn previews(
    campaign: &Campaign,
    content: &str,
    template: Option<&Template>,
) -> laravel::Result<Vec<serde_json::Value>> {
    let Some(template) = template else {
        return Ok(Vec::new());
    };
    let mut languages: Vec<String> = match &campaign.locale {
        Some(locale) => vec![locale.clone()],
        None => {
            delivery::audience(campaign.site_id, None, &campaign.audience_filter())
                .pluck(Subscriber::locale)
                .await?
        }
    };
    languages.sort();
    languages.dedup();
    if languages.is_empty() {
        languages.push(i18n::locales().content_default());
    }

    let mut previews = Vec::new();
    for locale in languages {
        let Some(version) = template.for_locale(&locale).await? else {
            continue;
        };
        let values = values(campaign, content, "#".to_owned())
            .text("unsubscribe_label", i18n::translate(&locale, "Unsubscribe"));
        let rendered = match campaign.is_mjml() {
            true => sending::render_mjml(&campaign.body, &version.subject, &values).await?,
            false => sending::render(&version, &values).await?,
        };
        let preview = match rendered {
            Ok(rendered) => json!({ "locale": locale, "html": rendered.html, "error": null }),
            Err(problem) => json!({ "locale": locale, "html": null, "error": problem.message }),
        };
        previews.push(preview);
    }
    Ok(previews)
}

async fn tag_names(audience: &Audience) -> laravel::Result<Vec<String>> {
    Tag::on_site()
        .filter(Tag::id.is_in(audience.tags.clone()))
        .order_by(Tag::name.asc())
        .pluck(Tag::name)
        .await
}

fn locales() -> Vec<String> {
    i18n::locales().supported()
}

fn locale(input: &CampaignInput) -> laravel::Result<Option<String>> {
    checked_locale(input.locale.as_deref())
}

/// One of the site's languages, or `None` for all of them.
pub(super) fn checked_locale(locale: Option<&str>) -> laravel::Result<Option<String>> {
    match locale.map(str::trim).filter(|locale| !locale.is_empty()) {
        None => Ok(None),
        Some(locale) if locales().iter().any(|supported| supported == locale) => Ok(Some(locale.to_owned())),
        Some(_) => invalid!(locale => "Choose one of the site's languages."),
    }
}

/// `audience` with only the site's tags and known sources, and its dates checked.
pub(super) async fn checked_audience(audience: Option<Audience>) -> laravel::Result<Audience> {
    let mut audience = audience.unwrap_or_default();
    let known: Vec<u64> = Tag::on_site().pluck(Tag::id).await?;
    audience.tags.retain(|tag| known.contains(tag));
    audience.tags.sort_unstable();
    audience.tags.dedup();
    audience
        .sources
        .retain(|source| SOURCES.iter().any(|(value, _)| value == source));
    for date in [&mut audience.confirmed_from, &mut audience.confirmed_until] {
        *date = date
            .take()
            .map(|date| date.trim().to_owned())
            .filter(|date| !date.is_empty());
        if date
            .as_deref()
            .is_some_and(|date| format!("{date}T00:00:00Z").parse::<laravel::time::Timestamp>().is_err())
        {
            invalid!(audience => "Enter dates as YYYY-MM-DD.");
        }
    }
    Ok(audience)
}

/// The site's saved audiences, by name, as the editor picks them.
async fn saved_audiences() -> laravel::Result<Vec<serde_json::Value>> {
    Ok(SavedAudience::on_site()
        .order_by(SavedAudience::name.asc())
        .get()
        .await?
        .into_iter()
        .map(|saved| {
            json!({
                "id": saved.id,
                "name": saved.name,
                "locale": saved.locale,
                "audience": saved.audience_filter(),
            })
        })
        .collect())
}
