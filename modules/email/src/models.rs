use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use ts_rs::TS;

/// Marketing email goes only to people who agreed to it and always carries an unsubscribe link;
/// transactional email answers something the person did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Transactional,
    Marketing,
}

impl Kind {
    pub const ALL: [Kind; 2] = [Kind::Transactional, Kind::Marketing];

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Transactional => "transactional",
            Kind::Marketing => "marketing",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == value)
    }
}

/// An email template on one site, found by its key. Its MJML is in [`Version`]s, one per save and
/// language; the newest of a language is the one sent.
#[model(table = "email_templates", hooks)]
#[derive(TS)]
#[ts(export, rename = "EmailTemplate")]
pub struct Template {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub key: String,
    pub name: String,
    /// `transactional` or `marketing`.
    pub kind: String,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

impl Template {
    pub fn email_kind(&self) -> Kind {
        Kind::parse(&self.kind).unwrap_or(Kind::Transactional)
    }

    /// The newest version in `locale`.
    pub async fn latest(&self, locale: &str) -> laravel::Result<Option<Version>> {
        Version::query()
            .filter(Version::template_id.eq(self.id))
            .filter(Version::locale.eq(locale))
            .order_by(Version::id.desc())
            .first()
            .await
    }

    /// The newest version in `locale`, else in the site's default language, else any.
    pub async fn for_locale(&self, locale: &str) -> laravel::Result<Option<Version>> {
        if let Some(version) = self.latest(locale).await? {
            return Ok(Some(version));
        }
        let default = cms_kernel::support::i18n::locales().content_default();
        if let Some(version) = self.latest(&default).await? {
            return Ok(Some(version));
        }
        Version::query()
            .filter(Version::template_id.eq(self.id))
            .order_by(Version::id.desc())
            .first()
            .await
    }
}

cms_kernel::site_owned!(Template);

#[factory(Template)]
pub struct TemplateFactory;

impl TemplateFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Template> {
        create!(Template {
            key: "welcome",
            name: "Welcome",
            kind: "transactional",
        })
    }
}

/// One save of a template in one language. Versions are never changed: restoring an old one saves
/// a copy as the newest.
#[model(table = "email_template_versions")]
#[derive(TS)]
#[ts(export, rename = "EmailTemplateVersion")]
pub struct Version {
    pub id: u64,
    pub template_id: u64,
    pub locale: String,
    pub subject: String,
    #[default]
    pub preheader: String,
    pub mjml: String,
    #[default]
    pub note: String,
    pub created_by: Option<u64>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

/// One email sent through a template: who it went to (as a hash of the address, or their user id),
/// from what, and what became of it. Pruned by `cms:prune` like other logs.
#[model(table = "email_sends", hooks)]
pub struct Send {
    pub id: u64,
    #[default]
    pub site_id: u64,
    /// What sent it: `test`, `newsletter`, `core` or `plugin:<id>`.
    pub source: String,
    pub template_id: Option<u64>,
    pub version_id: Option<u64>,
    pub user_id: Option<u64>,
    pub address_hash: String,
    pub kind: String,
    #[default]
    /// `queued`, `sent`, `failed`, `suppressed` (not sent: the address is on the suppression list),
    /// `bounced`, `soft_bounced` or `complained`.
    pub status: String,
    pub error: Option<String>,
    /// The mail provider's id for it, which bounce reports name.
    pub provider_message_id: Option<String>,
    /// What it was part of, such as `newsletter:12` for a campaign; its opens and clicks are counted under it.
    pub reference: Option<String>,
    pub sent_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(Send);

/// How much of what people do with an email is recorded. Each step includes the one before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tracking {
    Off,
    /// Opens and clicks per campaign and per link, with nothing about who.
    Counts,
    /// Also who opened and clicked, as [`Event`]s of their send.
    Person,
}

impl Tracking {
    pub const ALL: [Tracking; 3] = [Tracking::Off, Tracking::Counts, Tracking::Person];

    pub fn as_str(self) -> &'static str {
        match self {
            Tracking::Off => "off",
            Tracking::Counts => "counts",
            Tracking::Person => "person",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tracking| tracking.as_str() == value)
    }

    /// The site's setting under Admin → Settings → Email.
    pub async fn of_site() -> laravel::Result<Tracking> {
        let settings = cms_kernel::modules::settings::of("email".to_owned()).await?;
        Ok(Tracking::parse(settings.text("tracking")).unwrap_or(Tracking::Counts))
    }
}

/// Opens (`url` empty) or clicks on one link, counted for everything sent under a reference.
#[model(table = "email_link_counts", hooks)]
pub struct LinkCount {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub reference: String,
    /// `open` or `click`.
    pub kind: String,
    pub url: String,
    #[serde(skip)]
    pub url_hash: String,
    #[default]
    pub count: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(LinkCount);

impl LinkCount {
    /// Opens and clicks under `reference`: `(opens, clicks, clicks per link, most first)`.
    pub async fn of(reference: &str) -> laravel::Result<(i64, i64, Vec<(String, i64)>)> {
        let counts = LinkCount::on_site()
            .filter(LinkCount::reference.eq(reference))
            .order_by(LinkCount::count.desc())
            .get()
            .await?;
        let opens = counts
            .iter()
            .filter(|count| count.kind == "open")
            .map(|count| i64::from(count.count))
            .sum();
        let links: Vec<(String, i64)> = counts
            .into_iter()
            .filter(|count| count.kind == "click")
            .map(|count| (count.url, i64::from(count.count)))
            .collect();
        Ok((opens, links.iter().map(|(_, clicks)| clicks).sum(), links))
    }
}

/// One open or click of one send, kept only when the site tracks per person.
#[model(table = "email_events", hooks)]
pub struct Event {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub send_id: u64,
    /// `open` or `click`.
    pub kind: String,
    pub url: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(Event);

/// An address the site doesn't email, kept as a hash so it outlives the address itself: someone who
/// unsubscribed or complained isn't emailed again if the address comes back.
#[model(table = "email_suppressions", hooks)]
#[derive(TS)]
#[ts(export, rename = "EmailSuppression")]
#[serde(rename_all = "camelCase")]
pub struct Suppression {
    #[ts(type = "number")]
    pub id: u64,
    #[default]
    #[ts(skip)]
    pub site_id: u64,
    pub address_hash: String,
    /// `all` (no email at all), `marketing` (no marketing email) or `source:<source>` (no
    /// marketing email from one sender, such as `source:newsletter`).
    pub scope: String,
    /// `unsubscribed`, `bounced`, `complained` or `manual`.
    pub reason: String,
    /// What added it: `unsubscribe`, a provider's name, `mailbox` or `admin`.
    pub source: String,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(skip)]
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(Suppression);

impl Suppression {
    /// Whether the site keeps `kind` email from `source` away from the address with this hash.
    pub async fn blocks(address_hash: &str, kind: Kind, source: &str) -> laravel::Result<Option<Suppression>> {
        let scopes = match kind {
            Kind::Transactional => vec!["all".to_owned()],
            Kind::Marketing => vec!["all".to_owned(), "marketing".to_owned(), format!("source:{source}")],
        };
        Suppression::on_site()
            .filter(Suppression::address_hash.eq(address_hash))
            .filter(Suppression::scope.is_in(scopes))
            .first()
            .await
    }

    /// Adds the address to the site's list for `scope`, unless it's there already.
    pub async fn add(address_hash: &str, scope: &str, reason: &str, source: &str) -> laravel::Result<bool> {
        let exists = Suppression::on_site()
            .filter(Suppression::address_hash.eq(address_hash))
            .filter(Suppression::scope.eq(scope))
            .count()
            .await?
            > 0;
        if !exists {
            create!(Suppression {
                address_hash: address_hash,
                scope: scope,
                reason: reason,
                source: source,
            })
            .await?;
        }
        Ok(!exists)
    }
}

/// Which MJML compiler the whole installation uses: `builtin` (`mrml`) or `api`, the official MJML
/// API with its application id and secret. One row, or none for the built-in one.
#[model(table = "email_compiler_settings")]
pub struct CompilerSettings {
    pub id: u64,
    #[default]
    pub compiler: String,
    #[default]
    pub api_app_id: String,
    #[serde(skip)]
    pub api_secret: Option<laravel::crypt::Encrypted<String>>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl CompilerSettings {
    pub async fn current() -> laravel::Result<Option<CompilerSettings>> {
        CompilerSettings::query().first().await
    }

    /// The application id and secret, while the MJML API is chosen and both are set.
    pub fn api(&self) -> Option<(String, String)> {
        let secret = self
            .api_secret
            .as_ref()
            .map(|secret| secret.as_ref().to_owned())
            .unwrap_or_default();
        (self.compiler == "api" && !self.api_app_id.is_empty() && !secret.is_empty())
            .then(|| (self.api_app_id.clone(), secret))
    }
}

/// The secret a mail provider's bounce webhook is checked with, one per provider name, for the
/// whole installation: the main provider's and each backup's.
#[model(table = "email_webhook_secrets")]
pub struct WebhookSecret {
    pub id: u64,
    pub provider: String,
    #[serde(skip)]
    pub secret: laravel::crypt::Encrypted<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl WebhookSecret {
    /// The saved secret for `provider`, if there is one.
    pub async fn of(provider: &str) -> laravel::Result<Option<String>> {
        Ok(WebhookSecret::query()
            .filter(WebhookSecret::provider.eq(provider))
            .first()
            .await?
            .map(|saved| saved.secret.as_ref().to_owned())
            .filter(|secret| !secret.is_empty()))
    }
}

/// The IMAP mailbox bounce reports are read from when email goes out over SMTP, for every site.
/// One row, or none.
#[model(table = "email_bounce_settings")]
pub struct BounceSettings {
    pub id: u64,
    #[default]
    pub mailbox_host: String,
    #[default]
    pub mailbox_port: i64,
    #[default]
    pub mailbox_username: String,
    #[serde(skip)]
    pub mailbox_password: Option<laravel::crypt::Encrypted<String>>,
    pub mailbox_checked_at: Option<Timestamp>,
    pub mailbox_error: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl BounceSettings {
    pub async fn current() -> laravel::Result<Option<BounceSettings>> {
        BounceSettings::query().first().await
    }

    pub fn mailbox_password_text(&self) -> String {
        self.mailbox_password
            .as_ref()
            .map(|password| password.as_ref().to_owned())
            .unwrap_or_default()
    }
}
