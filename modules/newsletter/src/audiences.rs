//! The newsletter's side of `support::template_mail`: its subscribers as audiences that other code,
//! such as plugins, may send a template to (`newsletter`, `newsletter:<locale>`,
//! `newsletter:audience:<id>` for a saved audience). Each subscriber gets it in their language with
//! their own unsubscribe link, in batches like a campaign.

use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use serde_json::Value;

use cms_kernel::support::template_mail::{Audience as Offered, TemplateMail, To};
use cms_kernel::support::{i18n, sites};
use cms_module_email::mjml::Values;
use cms_module_email::sending::{self, Outgoing};

use crate::NewsletterConfig;
use crate::delivery::{audience, unsubscribe_url};
use crate::models::{Audience, SavedAudience, Subscriber};

pub async fn offered() -> laravel::Result<Vec<Offered>> {
    let site = sites::current_id();
    let mut offered = vec![Offered {
        key: "newsletter".into(),
        label: "Newsletter subscribers".into(),
        size: audience(site, None, &Audience::default()).count().await?,
    }];
    for locale in i18n::locales().supported() {
        offered.push(Offered {
            label: format!("Newsletter subscribers ({locale})"),
            size: audience(site, Some(&locale), &Audience::default()).count().await?,
            key: format!("newsletter:{locale}"),
        });
    }
    for saved in SavedAudience::on_site()
        .order_by(SavedAudience::name.asc())
        .get()
        .await?
    {
        offered.push(Offered {
            key: format!("newsletter:audience:{}", saved.id),
            label: saved.name.clone(),
            size: audience(site, saved.locale.as_deref(), &saved.audience_filter())
                .count()
                .await?,
        });
    }
    Ok(offered)
}

/// The language and filter an audience's key names, if it names one on the current site.
async fn named(key: &str) -> laravel::Result<Option<(Option<String>, Audience)>> {
    Ok(match key.strip_prefix("newsletter") {
        Some("") => Some((None, Audience::default())),
        Some(rest) => match rest.strip_prefix(":audience:") {
            Some(id) => match id.parse::<u64>() {
                Ok(id) => SavedAudience::on_site()
                    .filter(SavedAudience::id.eq(id))
                    .first()
                    .await?
                    .map(|saved| (saved.locale.clone(), saved.audience_filter())),
                Err(_) => None,
            },
            None => rest
                .strip_prefix(':')
                .filter(|locale| i18n::locales().supported().iter().any(|own| own == locale))
                .map(|locale| (Some(locale.to_owned()), Audience::default())),
        },
        None => None,
    })
}

pub async fn send(mail: &TemplateMail) -> laravel::Result<Option<u64>> {
    let To::Audience(key) = &mail.to else {
        return Ok(None);
    };
    let Some((locale, filter)) = named(key).await? else {
        return Ok(None);
    };
    let site = sites::current_id();
    let size = audience(site, locale.as_deref(), &filter).count().await?;
    SendToAudience {
        site_id: site,
        audience: key.clone(),
        template: mail.template.clone(),
        data: mail.data.to_string(),
        source: mail.source.clone(),
        reference: format!("{}:{}", mail.source, laravel::now().timestamp().as_millisecond()),
        after: 0,
    }
    .dispatch()
    .await?;
    Ok(Some(size))
}

/// One batch of a template email to an audience, then the next a minute later.
#[derive(Queueable)]
pub struct SendToAudience {
    pub site_id: u64,
    pub audience: String,
    pub template: String,
    pub data: String,
    pub source: String,
    pub reference: String,
    /// The last subscriber reached.
    pub after: u64,
}

#[job(tries = 3, backoff = [1.minutes(), 5.minutes()], timeout = 10.minutes())]
impl SendToAudience {
    async fn handle(self) -> laravel::Result<()> {
        sites::enter(self.site_id);
        let Some((locale, filter)) = named(&self.audience).await? else {
            return Ok(());
        };
        let per_minute = laravel::config()
            .section::<NewsletterConfig>()
            .per_minute
            .clamp(1, 10_000);
        let batch: Vec<Subscriber> = audience(self.site_id, locale.as_deref(), &filter)
            .filter(Subscriber::id.gt(self.after))
            .order_by(Subscriber::id.asc())
            .limit(per_minute as u64)
            .get()
            .await?;
        let data: Value = serde_json::from_str(&self.data).unwrap_or_default();
        for subscriber in &batch {
            let values = Values::from_json(&data).text(
                "unsubscribe_url",
                unsubscribe_url(subscriber.site_id, &subscriber.token, None).await?,
            );
            if let Err(error) = sending::send(Outgoing {
                to: subscriber.email.clone(),
                template: self.template.clone(),
                locale: subscriber.locale.clone(),
                values,
                source: self.source.clone(),
                reference: Some(self.reference.clone()),
                ..Outgoing::default()
            })
            .await
            {
                // A template that can't be sent won't send to the next subscriber either.
                laravel::report(error);
                return Ok(());
            }
        }
        if let (Some(last), true) = (batch.last(), batch.len() == per_minute as usize) {
            SendToAudience { after: last.id, ..self }
                .dispatch()
                .delay(1.minutes())
                .await?;
        }
        Ok(())
    }
}
