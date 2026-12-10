//! Campaigns: written in Markdown, previewed as subscribers will see them, then tested and sent
//! (see `deliveries`). Only drafts can be edited or deleted.

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::delivery::recipients;
use crate::models::Campaign;
use cms_kernel::http::precognition;
use cms_kernel::models::User;
use cms_kernel::support::i18n::LocaleConfig;
use cms_kernel::support::markdown;

#[laravel::input]
#[validate(authenticated)]
pub struct CampaignInput {
    #[validate(required, max_length(200))]
    subject: String,
    #[validate(required, max_length(100000))]
    body: String,
    /// A language code to send only to subscribers in it; empty for everyone.
    #[serde(default)]
    #[validate(max_length(16))]
    locale: Option<String>,
}

pub async fn index() -> laravel::Result<Page> {
    let campaigns = Campaign::on_site()
        .order_by(Campaign::id.desc())
        .paginate(20)
        .await?
        .with_query_string();

    Ok(inertia::render("admin/newsletter/Campaigns", props! { campaigns }))
}

pub async fn create() -> Page {
    inertia::render(
        "admin/newsletter/Campaign",
        props! { "campaign" => None::<Campaign>, "languages" => locales() },
    )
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
    let locale = locale(input)?;
    let campaign = create!(Campaign {
        subject: input.subject.trim(),
        body: input.body.as_str(),
        locale,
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

/// The preview, as subscribers will see it, with the send and test buttons or the counts so far.
pub async fn show(campaign: Campaign) -> laravel::Result<Page> {
    let html = markdown::to_safe_html(&campaign.body);
    let audience = match campaign.is_draft() {
        true => recipients(&campaign).count().await?,
        false => u64::try_from(campaign.recipients).unwrap_or_default(),
    };

    Ok(inertia::render(
        "admin/newsletter/Preview",
        props! { campaign, html, audience },
    ))
}

pub async fn edit(campaign: Campaign) -> laravel::Result<Page> {
    laravel::abort_unless(campaign.is_draft(), 404)?;

    Ok(inertia::render(
        "admin/newsletter/Campaign",
        props! { "campaign" => Some(campaign), "languages" => locales() },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut campaign: Campaign,
    precognition::Form(input): precognition::Form<CampaignInput>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(campaign.is_draft(), 404)?;
    let locale = locale(&input)?;
    update!(campaign {
        subject: input.subject.trim(),
        body: input.body.as_str(),
        locale,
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

fn locales() -> Vec<String> {
    laravel::config().section::<LocaleConfig>().supported()
}

fn locale(input: &CampaignInput) -> laravel::Result<Option<String>> {
    match input
        .locale
        .as_deref()
        .map(str::trim)
        .filter(|locale| !locale.is_empty())
    {
        None => Ok(None),
        Some(locale) if locales().iter().any(|supported| supported == locale) => Ok(Some(locale.to_owned())),
        Some(_) => invalid!(locale => "Choose one of the site's languages."),
    }
}
