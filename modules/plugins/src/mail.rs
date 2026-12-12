//! Email from plugins (capability `mail`): template emails sent through the email module, to the
//! kinds of recipient the plugin declared and the admin approved. A plugin never gets an address:
//! it names users, staff by permission, a person token, an address an admin typed into its
//! settings, or an audience, and only with `mail-anyone` an address of its own. Every send and
//! every refusal is logged in `plugin_mails`, which the limits are counted from.

use laravel::cache;
use laravel::model::create;
use laravel::prelude::*;
use serde_json::Value;

use cms_kernel::events::Person;
use cms_kernel::models::{Permission, User};
use cms_kernel::notices::{self, Audience};
use cms_kernel::support::template_mail::{self, TemplateMail, To};

use crate::models::{PluginMail, PluginSite};
use crate::people::{self, address_hash};
use crate::runtime::{Caller, host};

/// How many emails a plugin may send on a site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub per_hour: u32,
    pub per_day: u32,
}

/// No one gets more than this many a day from one plugin.
pub const PER_RECIPIENT_DAY: i64 = 5;

/// Sends with the same `once` key reach a recipient once within this many days.
const ONCE_DAYS: i64 = 30;

impl Limits {
    /// The defaults: lower for a plugin that may email any address.
    pub fn default_for(anyone: bool) -> Self {
        match anyone {
            true => Self {
                per_hour: 50,
                per_day: 200,
            },
            false => Self {
                per_hour: 200,
                per_day: 1000,
            },
        }
    }

    /// The limits for `plugin` on `site`: the admin's, or the defaults.
    pub async fn of(plugin: u64, site: u64, anyone: bool) -> laravel::Result<Self> {
        let default = Self::default_for(anyone);
        let row = PluginSite::query()
            .filter(PluginSite::plugin_id.eq(plugin))
            .filter(PluginSite::site_id.eq(site))
            .first()
            .await?;
        let own =
            |value: Option<i32>, default: u32| value.and_then(|value| u32::try_from(value).ok()).unwrap_or(default);
        Ok(match row {
            Some(row) => Self {
                per_hour: own(row.mail_per_hour, default.per_hour),
                per_day: own(row.mail_per_day, default.per_day),
            },
            None => default,
        })
    }
}

/// The site's templates, as key and name.
pub async fn templates() -> Result<Vec<(String, String)>, String> {
    let templates = template_mail::templates().await.map_err(|error| error.to_string())?;
    Ok(templates
        .into_iter()
        .map(|template| (template.key, template.name))
        .collect())
}

/// The audiences, as key, label and size.
pub async fn audiences() -> Result<Vec<(String, String, u32)>, String> {
    let audiences = template_mail::audiences().await.map_err(|error| error.to_string())?;
    Ok(audiences
        .into_iter()
        .map(|audience| {
            (
                audience.key,
                audience.label,
                u32::try_from(audience.size).unwrap_or(u32::MAX),
            )
        })
        .collect())
}

/// One recipient, as the email module sends to them.
struct Addressee {
    address: String,
    user_id: Option<u64>,
    locale: Option<String>,
}

/// Sends `mail` for `caller` on `site`, or says why not. Refusals are logged too.
pub async fn send(caller: &Caller, site: u64, mail: host::Mail) -> Result<u64, String> {
    let log = Log {
        caller,
        site,
        template: &mail.template,
        once: mail.once.as_deref(),
    };
    let prepared = match prepare(caller, site, &mail).await {
        Ok(prepared) => prepared,
        Err(error) => {
            log.refused(&describe(&mail.to), &error).await;
            return Err(error);
        }
    };
    // One send at a time per plugin and site, across servers: the limits are checked against what
    // was sent, so sends at once could otherwise all fit under them.
    let lock = cache::lock(&format!("plugin-mail:{}:{site}", caller.plugin_id), 2.minutes())
        .map_err(|error| error.to_string())?;
    lock.block(30.seconds())
        .get(|| async {
            Ok(match prepared {
                Prepared::Audience(key, size) => log.send_audience(&key, size, &mail).await,
                Prepared::People(addressees) => log.send_people(addressees, &mail).await,
            })
        })
        .await
        .map_err(|error| error.to_string())?
}

enum Prepared {
    Audience(String, u64),
    People(Vec<Addressee>),
}

/// Checks `mail` against what the plugin declared and the template's kind, and finds who it goes to.
async fn prepare(caller: &Caller, site: u64, mail: &host::Mail) -> Result<Prepared, String> {
    let kind = kind(&mail.to);
    if !caller.recipients.iter().any(|own| own == kind) {
        return Err(format!(
            "The plugin didn't declare \"{kind}\" among the recipients it may email."
        ));
    }
    let templates = template_mail::templates().await.map_err(|error| error.to_string())?;
    let Some(template) = templates.iter().find(|template| template.key == mail.template) else {
        return Err(format!("There is no email template \"{}\".", mail.template));
    };
    let to_audience = matches!(mail.to, host::Recipient::Audience(_));
    if template.marketing && !to_audience {
        return Err("A marketing template goes only to an audience of people who agreed to it.".into());
    }
    if !template.marketing && to_audience {
        return Err("A transactional template can't go to an audience.".into());
    }
    if serde_json::from_str::<Value>(&mail.data).map_or(true, |data| !data.is_object()) {
        return Err("The data must be a JSON object.".into());
    }

    let locale = mail.locale.clone();
    let address = |address: String, user_id: Option<u64>, own: Option<String>| Addressee {
        address,
        user_id,
        locale: locale.clone().or(own),
    };
    Ok(Prepared::People(match &mail.to {
        host::Recipient::Audience(key) => {
            let audiences = template_mail::audiences().await.map_err(|error| error.to_string())?;
            let Some(audience) = audiences.into_iter().find(|audience| audience.key == *key) else {
                return Err(format!("There is no audience \"{key}\"."));
            };
            return Ok(Prepared::Audience(audience.key, audience.size));
        }
        host::Recipient::User(id) => {
            let user = user(*id).await?;
            vec![address(user.email, Some(user.id), user.locale)]
        }
        host::Recipient::Staff(key) => {
            let Some(permission) = Permission::from_key(key) else {
                return Err(format!("There is no permission \"{key}\"."));
            };
            notices::recipients(&Audience::Permission(permission), None)
                .await
                .map_err(|error| error.to_string())?
                .into_iter()
                .map(|user| address(user.email, Some(user.id), user.locale))
                .collect()
        }
        host::Recipient::Person(token) => match people::person(caller.plugin_id, site, token)
            .await
            .map_err(|error| error.to_string())?
        {
            Some(Person::User(id)) => {
                let user = user(id).await?;
                vec![address(user.email, Some(user.id), user.locale)]
            }
            Some(Person::Address(email)) => vec![address(email, None, None)],
            None => return Err("That person token isn't one this plugin got here, or it has expired.".into()),
        },
        host::Recipient::Setting(key) => {
            let typed = caller
                .settings
                .iter()
                .find(|(own, _)| own == key)
                .and_then(|(_, value)| value.as_str())
                .map(str::trim)
                .unwrap_or_default();
            if !is_address(typed) {
                return Err(format!("The setting \"{key}\" doesn't hold an email address."));
            }
            vec![address(typed.to_lowercase(), None, None)]
        }
        host::Recipient::Address(typed) => {
            let typed = typed.trim();
            if !is_address(typed) {
                return Err(format!("\"{typed}\" isn't an email address."));
            }
            vec![address(typed.to_lowercase(), None, None)]
        }
    }))
}

/// Writes to `plugin_mails` and sends, within the limits.
struct Log<'a> {
    caller: &'a Caller,
    site: u64,
    template: &'a str,
    once: Option<&'a str>,
}

impl Log<'_> {
    fn rows(&self) -> laravel::db::Builder<PluginMail> {
        PluginMail::query()
            .filter(PluginMail::plugin_id.eq(self.caller.plugin_id))
            .filter(PluginMail::site_id.eq(self.site))
    }

    async fn sent_since(&self, since: laravel::time::Timestamp) -> Result<i64, String> {
        let rows = self
            .rows()
            .filter(PluginMail::status.eq("sent"))
            .filter(PluginMail::created_at.ge(since))
            .get()
            .await
            .map_err(|error| error.to_string())?;
        Ok(rows.iter().map(|row| i64::from(row.count)).sum())
    }

    /// Refuses `count` more emails over the hourly or daily limit.
    async fn within_limits(&self, count: u64) -> Result<(), String> {
        let anyone = self.caller.capabilities.iter().any(|own| own == "mail-anyone");
        let limits = Limits::of(self.caller.plugin_id, self.site, anyone)
            .await
            .map_err(|error| error.to_string())?;
        let count = i64::try_from(count).unwrap_or(i64::MAX);
        let now = laravel::now();
        if self.sent_since((now.clone() - 1.hours()).timestamp()).await? + count > i64::from(limits.per_hour) {
            return Err(format!(
                "Over the plugin's limit of {} emails an hour.",
                limits.per_hour
            ));
        }
        if self.sent_since((now - 24.hours()).timestamp()).await? + count > i64::from(limits.per_day) {
            return Err(format!("Over the plugin's limit of {} emails a day.", limits.per_day));
        }
        Ok(())
    }

    /// Whether `recipient` already got this `once` key.
    async fn already(&self, recipient: &str) -> Result<Option<u64>, String> {
        let Some(once) = self.once else {
            return Ok(None);
        };
        let row = self
            .rows()
            .filter(PluginMail::recipient.eq(recipient))
            .filter(PluginMail::once_key.eq(once))
            .filter(PluginMail::status.eq("sent"))
            .filter(PluginMail::created_at.ge((laravel::now() - (ONCE_DAYS * 24).hours()).timestamp()))
            .first()
            .await
            .map_err(|error| error.to_string())?;
        Ok(row.map(|row| row.id))
    }

    async fn write(&self, recipient: &str, count: i32, status: &str, error: Option<&str>) -> Result<u64, String> {
        let error: Option<String> = error.map(|error| error.chars().take(500).collect());
        create!(PluginMail {
            plugin_id: self.caller.plugin_id,
            site_id: self.site,
            template: self.template.chars().take(120).collect::<String>(),
            recipient: recipient,
            count: count,
            once_key: self.once.map(|once| once.chars().take(200).collect::<String>()),
            status: status,
            error: error,
        })
        .await
        .map(|row| row.id)
        .map_err(|error| error.to_string())
    }

    async fn refused(&self, recipient: &str, error: &str) {
        if let Err(failure) = self.write(recipient, 0, "refused", Some(error)).await {
            tracing::warn!(plugin = self.caller.key, %failure, "couldn't log a refused plugin email");
        }
    }

    async fn send_audience(&self, key: &str, size: u64, mail: &host::Mail) -> Result<u64, String> {
        let recipient = format!("audience:{key}");
        if let Some(id) = self.already(&recipient).await? {
            return Ok(id);
        }
        if let Err(error) = self.within_limits(size).await {
            self.refused(&recipient, &error).await;
            return Err(error);
        }
        self.deliver(To::Audience(key.to_owned()), None, mail).await?;
        self.write(&recipient, i32::try_from(size).unwrap_or(i32::MAX), "sent", None)
            .await
    }

    async fn send_people(&self, addressees: Vec<Addressee>, mail: &host::Mail) -> Result<u64, String> {
        let day_ago = (laravel::now() - 24.hours()).timestamp();
        let mut due = Vec::new();
        let mut last = 0;
        for addressee in addressees {
            let recipient = address_hash(&addressee.address);
            if let Some(id) = self.already(&recipient).await? {
                last = id;
                continue;
            }
            let today = self
                .rows()
                .filter(PluginMail::recipient.eq(recipient.as_str()))
                .filter(PluginMail::status.eq("sent"))
                .filter(PluginMail::created_at.ge(day_ago))
                .count()
                .await
                .map_err(|error| error.to_string())?;
            if today >= PER_RECIPIENT_DAY as u64 {
                self.refused(&recipient, "This person already got 5 emails from the plugin today.")
                    .await;
                continue;
            }
            due.push((recipient, addressee));
        }
        if due.is_empty() {
            return Ok(last);
        }
        if let Err(error) = self.within_limits(due.len() as u64).await {
            for (recipient, _) in &due {
                self.refused(recipient, &error).await;
            }
            return Err(error);
        }
        for (recipient, addressee) in due {
            let to = To::Address {
                address: addressee.address,
                user_id: addressee.user_id,
            };
            if let Err(error) = self.deliver(to, addressee.locale, mail).await {
                self.refused(&recipient, &error).await;
                return Err(error);
            }
            last = self.write(&recipient, 1, "sent", None).await?;
        }
        Ok(last)
    }

    async fn deliver(&self, to: To, locale: Option<String>, mail: &host::Mail) -> Result<(), String> {
        let sent = template_mail::send(&TemplateMail {
            to,
            template: mail.template.clone(),
            data: serde_json::from_str(&mail.data).unwrap_or_default(),
            locale,
            source: format!("plugin:{}", self.caller.key),
        })
        .await
        .map_err(|error| error.to_string())?;
        match sent {
            Some(_) => Ok(()),
            None => Err("No module sends this email: is the email module switched on?".into()),
        }
    }
}

fn kind(to: &host::Recipient) -> &'static str {
    match to {
        host::Recipient::User(_) => "user",
        host::Recipient::Staff(_) => "staff",
        host::Recipient::Person(_) => "person",
        host::Recipient::Setting(_) => "setting",
        host::Recipient::Audience(_) => "audience",
        host::Recipient::Address(_) => "address",
    }
}

/// What the log keeps about a refused recipient: never an address in the clear.
fn describe(to: &host::Recipient) -> String {
    match to {
        host::Recipient::User(id) => format!("user:{id}"),
        host::Recipient::Staff(key) => format!("staff:{key}"),
        host::Recipient::Person(_) => "person".into(),
        host::Recipient::Setting(key) => format!("setting:{key}"),
        host::Recipient::Audience(key) => format!("audience:{key}"),
        host::Recipient::Address(address) => address_hash(address),
    }
    .chars()
    .take(200)
    .collect()
}

async fn user(id: u64) -> Result<User, String> {
    match User::find(id).await {
        Ok(Some(user)) if user.suspended_at.is_none() => Ok(user),
        Ok(_) => Err(format!("There is no user {id} to email.")),
        Err(error) => Err(error.to_string()),
    }
}

/// Good enough to catch typos; the mailer has the final say.
fn is_address(address: &str) -> bool {
    let Some((local, domain)) = address.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !address
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '<' | '>' | ',' | ';' | '"'))
}
