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
    /// `queued`, `sent` or `failed`.
    pub status: String,
    pub error: Option<String>,
    pub sent_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(Send);
