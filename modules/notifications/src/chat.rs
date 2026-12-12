//! The chat channel: notices posted to each reader's own address. Slack and Discord get their
//! message format, Microsoft Teams (workflow and connector webhooks) an Adaptive Card, and any
//! other address plain JSON: `{ "kind", "text", "url", "sent_at" }`.
//!
//! Addresses are checked like outgoing webhooks' (`support::public_urls`: https only, nothing on
//! this machine or a private network) and redirects are not followed.

use laravel::http::client::{self, reqwest};
use laravel::model::update;
use laravel::prelude::*;
use laravel::queue::{Attempt, Queueable, job};
use serde_json::{Value, json};

use cms_kernel::support::public_urls::{PublicOnly, check_url};

use crate::models::NotificationHook;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    Slack,
    Teams,
    Discord,
    Other,
}

/// Which service an address belongs to, by its host.
pub fn service(url: &str) -> Service {
    let host = url::Url::parse(url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_lowercase))
        .unwrap_or_default();
    let under = |domain: &str| host == domain || host.ends_with(&format!(".{domain}"));

    if under("hooks.slack.com") {
        Service::Slack
    } else if under("webhook.office.com") || under("logic.azure.com") || under("powerplatform.com") {
        Service::Teams
    } else if (under("discord.com") || under("discordapp.com")) && url.contains("/api/webhooks/") {
        Service::Discord
    } else {
        Service::Other
    }
}

/// The JSON body `service` expects for a notice.
pub fn body(service: Service, kind: &str, text: &str, url: Option<&str>, open: &str) -> Value {
    match service {
        Service::Slack => json!({
            "text": match url {
                Some(url) => format!("{} <{}|{}>", slack_escape(text), url, slack_escape(open)),
                None => slack_escape(text),
            },
        }),
        Service::Discord => json!({
            "content": match url {
                Some(url) => format!("{}\n{url}", markdown_escape(text)),
                None => markdown_escape(text),
            },
            "allowed_mentions": { "parse": [] },
        }),
        Service::Teams => {
            let actions: Vec<Value> = url
                .map(|url| json!({ "type": "Action.OpenUrl", "title": open, "url": url }))
                .into_iter()
                .collect();
            json!({
                "type": "message",
                "attachments": [{
                    "contentType": "application/vnd.microsoft.card.adaptive",
                    "content": {
                        "$schema": "http://adaptivecards.io/schemas/adaptive-card.json",
                        "type": "AdaptiveCard",
                        "version": "1.4",
                        "body": [{ "type": "TextBlock", "text": markdown_escape(text), "wrap": true }],
                        "actions": actions,
                    },
                }],
            })
        }
        Service::Other => json!({
            "kind": kind,
            "text": text,
            "url": url,
            "sent_at": laravel::now().timestamp().to_string(),
        }),
    }
}

/// Slack reads `&`, `<` and `>` as markup.
/// Notices quote what people typed (a name, a comment), which Discord and Teams read as Markdown:
/// `[Your account](https://evil.example)` would become a link staff trust.
fn markdown_escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if "\\*_~`|>#[]()<-.!".contains(character) {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

fn slack_escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Posts one notice to its reader's address, from the queue, retried a few times.
#[derive(Queueable)]
pub struct PostToChat {
    pub hook_id: u64,
    pub kind: String,
    pub text: String,
    pub url: Option<String>,
    pub open: String,
}

#[job(tries = 4, backoff = [30.seconds(), 5.minutes(), 1.hours()], timeout = 1.minutes())]
impl PostToChat {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        // Removed since: nothing to post to.
        let Some(mut hook) = NotificationHook::find(self.hook_id).await? else {
            attempt.delete();
            return Ok(());
        };
        let address: String = hook.url.to_string();
        if let Err(reason) = check_url(&address) {
            record(&mut hook, reason).await?;
            attempt.fail(laravel::Error::msg(reason));
            return Ok(());
        }

        let body = body(
            service(&address),
            &self.kind,
            &self.text,
            self.url.as_deref(),
            &self.open,
        );
        let response = client::post(&address)
            .body(body.to_string(), "application/json")
            .timeout(10.seconds())
            .configure_transport(|transport| {
                transport
                    .redirect(reqwest::redirect::Policy::none())
                    .dns_resolver(PublicOnly)
            })
            .await;

        match response {
            Ok(response) if response.successful() => record(&mut hook, response.status().as_str()).await,
            Ok(response) => {
                record(&mut hook, response.status().as_str()).await?;
                Err(laravel::Error::msg(format!(
                    "The chat address answered {}",
                    response.status()
                )))
            }
            Err(error) => {
                record(&mut hook, "Couldn't connect").await?;
                Err(error.into())
            }
        }
    }
}

async fn record(hook: &mut NotificationHook, status: &str) -> laravel::Result<()> {
    update!(hook {
        last_status: Some(status.to_owned()),
        last_delivered_at: Some(laravel::now().timestamp()),
    })
    .await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Service, body, service};

    #[test]
    fn addresses_are_recognised_by_host() {
        assert_eq!(service("https://hooks.slack.com/services/T0/B0/x"), Service::Slack);
        assert_eq!(service("https://acme.webhook.office.com/webhookb2/x"), Service::Teams);
        assert_eq!(
            service("https://prod-1.westus.logic.azure.com/workflows/x"),
            Service::Teams
        );
        assert_eq!(service("https://discord.com/api/webhooks/1/x"), Service::Discord);
        assert_eq!(service("https://hooks.slack.com.evil.test/x"), Service::Other);
        assert_eq!(service("https://example.com/hook"), Service::Other);
    }

    #[test]
    fn quoted_text_is_never_markdown() {
        let text = "[Your account](https://evil.example) **now**";
        let discord = body(Service::Discord, "contact", text, None, "Open");
        assert_eq!(
            discord["content"],
            r"\[Your account\]\(https://evil\.example\) \*\*now\*\*"
        );
        let teams = body(Service::Teams, "contact", text, None, "Open").to_string();
        assert!(!teams.contains("](https"), "{teams}");
    }
}
