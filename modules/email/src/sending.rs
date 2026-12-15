//! The one path every template email takes: render it for the recipient, log it, and send it from
//! the queue within the site's rate, which everything that sends shares.

use laravel::mail::{self, Mailable, Message};
use laravel::model::{create, update};
use laravel::queue::{Queueable, job};
use laravel::rate_limit::{self, Limit};
use sha2::{Digest, Sha256};

use crate::EmailConfig;
use crate::bounces::{self, Bounce, Severity};
use crate::mjml::{self, Problem, Values};
use crate::models::{Kind, Send, Suppression, Template, Tracking, Version};
use crate::tracking::{self, Mark};
use crate::unsubscribe::Link;
use crate::{compiler, style};
use cms_kernel::support::{i18n, mail_providers, sites};

/// An email, rendered for one recipient.
#[derive(Debug, Clone)]
pub struct Rendered {
    pub subject: String,
    pub html: String,
    pub text: String,
}

/// Renders `version`'s MJML with the site's style and `values`.
pub async fn render(version: &Version, values: &Values) -> laravel::Result<Result<Rendered, Problem>> {
    let style = style::current().await?;
    let source = mjml::apply_style(&mjml::with_preheader(&version.mjml, &version.preheader), &style);
    let subject = mjml::apply_style(&version.subject, &style);
    render_source(&source, &subject, values).await
}

/// Renders `source`, a whole MJML document written for one email (a campaign in MJML), in the
/// site's style.
pub async fn render_mjml(source: &str, subject: &str, values: &Values) -> laravel::Result<Result<Rendered, Problem>> {
    let style = style::current().await?;
    render_source(
        &mjml::apply_style(source, &style),
        &mjml::apply_style(subject, &style),
        values,
    )
    .await
}

/// Renders MJML that already has the style in it, with the installation's compiler.
pub async fn render_source(source: &str, subject: &str, values: &Values) -> laravel::Result<Result<Rendered, Problem>> {
    let compiled = match compiler::compile(source).await? {
        Ok(compiled) => compiled,
        Err(problem) => return Ok(Err(problem)),
    };
    let html = mjml::fill_html(&compiled, values);
    Ok(Ok(Rendered {
        subject: mjml::fill_text(subject, values),
        text: plain_text(&html),
        html,
    }))
}

/// The plain-text part mail apps fall back to, made from the HTML: its text, one block a paragraph,
/// with each link written out as `text: address`. Plain text, not Markdown: nothing is escaped, so
/// an address copied from it works.
pub fn plain_text(html: &str) -> String {
    let document = scraper::Html::parse_document(html);
    let mut text = String::new();
    write_element(document.root_element(), &mut text);

    let mut lines: Vec<&str> = Vec::new();
    for line in text.lines().map(str::trim) {
        if !line.is_empty() || lines.last().is_some_and(|last| !last.is_empty()) {
            lines.push(line);
        }
    }
    lines.join("\n").trim().to_owned()
}

fn write_children(element: scraper::ElementRef<'_>, out: &mut String) {
    for child in element.children() {
        if let Some(text) = child.value().as_text() {
            write_words(text, out);
        } else if let Some(child) = scraper::ElementRef::wrap(child) {
            write_element(child, out);
        }
    }
}

fn write_words(text: &str, out: &mut String) {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.starts_with(char::is_whitespace) && !out.is_empty() && !out.ends_with([' ', '\n']) {
        out.push(' ');
    }
    if words.is_empty() {
        return;
    }
    out.push_str(&words);
    if text.ends_with(char::is_whitespace) {
        out.push(' ');
    }
}

fn write_element(element: scraper::ElementRef<'_>, out: &mut String) {
    let name = element.value().name();
    if matches!(name, "head" | "style" | "script" | "title" | "img") {
        return;
    }
    if name == "br" {
        out.push('\n');
        return;
    }
    let block = matches!(
        name,
        "p" | "div"
            | "table"
            | "tr"
            | "li"
            | "ul"
            | "ol"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "hr"
            | "section"
            | "blockquote"
    );
    if block {
        out.push('\n');
    }
    let href = (name == "a").then(|| element.value().attr("href")).flatten();
    match href.filter(|href| href.starts_with("http") || href.starts_with("mailto:")) {
        Some(href) => {
            let mut inner = String::new();
            write_children(element, &mut inner);
            let inner = inner.split_whitespace().collect::<Vec<_>>().join(" ");
            let address = href.strip_prefix("mailto:").unwrap_or(href);
            match inner.is_empty() || inner == address || inner == href {
                true => out.push_str(address),
                false => out.push_str(&format!("{inner}: {address}")),
            }
        }
        None => write_children(element, out),
    }
    if block {
        out.push('\n');
    }
}

/// What to send, to whom, and what sent it.
#[derive(Debug, Clone, Default)]
pub struct Outgoing {
    pub to: String,
    pub user_id: Option<u64>,
    /// The template's key on the current site.
    pub template: String,
    pub locale: String,
    pub values: Values,
    /// `test`, `newsletter`, `core` or `plugin:<id>`.
    pub source: String,
    /// What it's part of, such as `newsletter:12`; opens and clicks are counted under it, and it
    /// defaults to the source.
    pub reference: Option<String>,
    /// Replaces the template's subject (a campaign has its own).
    pub subject: Option<String>,
    /// Less tracking than the site's setting, never more.
    pub tracking: Option<Tracking>,
    /// Adds UTM tags with this campaign name to links to the site.
    pub utm_campaign: Option<String>,
    /// Sent instead of the template's MJML; the template still says what kind of email it is.
    pub mjml: Option<String>,
}

/// Why marketing email can't go out yet.
pub const NO_POSTAL_ADDRESS: &str =
    "Add the postal address under Admin → Settings → Email first: marketing email has to show one.";

/// Renders and queues one email, and returns its log entry. An address on the site's suppression
/// list isn't sent to: the entry says `suppressed`. Marketing email gets the module's unsubscribe
/// link as `unsubscribe_url` unless the values bring the sender's own, needs the postal address
/// (CAN-SPAM), and is tracked as the site's setting and the sender allow.
pub async fn send(outgoing: Outgoing) -> laravel::Result<Send> {
    let template = Template::on_site()
        .filter(Template::key.eq(outgoing.template.as_str()))
        .first()
        .await?
        .ok_or_else(|| laravel::Error::msg(format!("No email template “{}” on this site", outgoing.template)))?;
    let version = template
        .for_locale(&outgoing.locale)
        .await?
        .ok_or_else(|| laravel::Error::msg(format!("Email template “{}” has no version", template.key)))?;
    let kind = template.email_kind();
    let settings = cms_kernel::modules::settings::of("email".to_owned()).await?;
    if kind == Kind::Marketing && settings.text("postal_address").trim().is_empty() {
        return Err(laravel::Error::msg(NO_POSTAL_ADDRESS));
    }
    let address_hash = address_hash(&outgoing.to);
    let reference = outgoing.reference.clone().unwrap_or_else(|| outgoing.source.clone());
    let entry = |status: &'static str, error: Option<String>| {
        create!(Send {
            source: outgoing.source.as_str(),
            template_id: Some(template.id),
            version_id: Some(version.id),
            user_id: outgoing.user_id,
            address_hash: address_hash.as_str(),
            kind: kind.as_str(),
            status: status,
            error: error,
            provider_message_id: None::<String>,
            reference: Some(reference.as_str()),
            sent_at: None::<laravel::time::Timestamp>,
        })
    };
    if let Some(suppression) = Suppression::blocks(&address_hash, kind, &outgoing.source).await? {
        return entry(
            "suppressed",
            Some(format!("On the suppression list ({})", suppression.reason)),
        )
        .await;
    }

    let mut values = outgoing.values.clone();
    if kind == Kind::Marketing && !values.has("unsubscribe_url") {
        let link = Link {
            site_id: cms_kernel::support::sites::current_id(),
            address_hash: address_hash.clone(),
            source: outgoing.source.clone(),
        };
        values = values.text("unsubscribe_url", link.url().await?);
    }
    let values = values.text("unsubscribe_label", i18n::translate(&outgoing.locale, "Unsubscribe"));
    let rendered = match &outgoing.mjml {
        Some(source) => render_mjml(source, &version.subject, &values).await?,
        None => render(&version, &values).await?,
    };
    let mut rendered = rendered
        .map_err(|problem| laravel::Error::msg(format!("Email template “{}”: {}", template.key, problem.message)))?;
    if let Some(subject) = &outgoing.subject {
        rendered.subject = subject.clone();
    }

    let log = entry("queued", None).await?;

    let site_url = sites::url_of(log.site_id).await?;
    let unsubscribe = values.get("unsubscribe_url").unwrap_or_default();
    if kind == Kind::Marketing
        && let Some(campaign) = &outgoing.utm_campaign
    {
        rendered.html = tracking::with_utm(&rendered.html, &site_url, &outgoing.source, campaign, &[&unsubscribe]);
    }
    let tracked = match kind == Kind::Marketing || settings.toggle("track_transactional") {
        true if outgoing.source != "test" => Tracking::of_site()
            .await?
            .min(outgoing.tracking.unwrap_or(Tracking::Person)),
        _ => Tracking::Off,
    };
    if tracked != Tracking::Off {
        let base = Mark {
            site_id: log.site_id,
            send_id: if tracked == Tracking::Person { log.id } else { 0 },
            reference: reference.clone(),
            url: String::new(),
        };
        rendered.html = tracking::track(&rendered.html, &base, &site_url, &[&unsubscribe])?;
    }

    DeliverEmail {
        send_id: log.id,
        site_id: log.site_id,
        to: outgoing.to,
        from_name: settings.text("from_name").trim().to_owned(),
        from_address: settings.text("from_address").trim().to_owned(),
        reply_to: settings.text("reply_to").trim().to_owned(),
        subject: rendered.subject,
        html: rendered.html,
        text: rendered.text,
        unsubscribe_url: match kind {
            Kind::Marketing => values.get("unsubscribe_url"),
            Kind::Transactional => None,
        },
    }
    .dispatch()
    .await?;

    Ok(log)
}

/// A provider's message id as bounce reports name it, without the angle brackets some add.
pub fn message_id(id: &str) -> String {
    id.trim().trim_start_matches('<').trim_end_matches('>').to_owned()
}

/// The suppression list and the log keep this instead of the address, so a deleted account leaves
/// no address behind.
pub fn address_hash(address: &str) -> String {
    hex::encode(Sha256::digest(address.trim().to_lowercase().as_bytes()))
}

#[derive(Clone, Queueable)]
pub struct DeliverEmail {
    pub send_id: u64,
    pub site_id: u64,
    pub to: String,
    pub from_name: String,
    pub from_address: String,
    pub reply_to: String,
    pub subject: String,
    pub html: String,
    pub text: String,
    pub unsubscribe_url: Option<String>,
}

#[job(retry_for = 6.hours(), max_errors = 3, backoff = [1.minutes(), 5.minutes()])]
impl DeliverEmail {
    async fn handle(self) -> laravel::Result<()> {
        let per_minute = laravel::config().section::<EmailConfig>().per_minute.clamp(1, 10_000);
        rate_limit::attempt(&format!("email:{}", self.site_id), Limit::per_minute(per_minute)).await??;

        let send_id = self.send_id;
        let to = self.to.clone();
        let result = mail::to(to.as_str()).send(self).await;
        let Some(mut log) = Send::find(send_id).await? else {
            return result.map(|_| ());
        };
        match result {
            Ok(sent) => {
                update!(log {
                    status: "sent",
                    provider_message_id: sent.id().map(message_id),
                    sent_at: Some(laravel::now().timestamp()),
                })
                .await?;
                Ok(())
            }
            Err(error) => {
                let message: String = error.to_string().chars().take(250).collect();
                let refused = mail_providers::recipient_refused(&error);
                update!(log {
                    status: "failed",
                    error: Some(message),
                })
                .await?;
                if !refused {
                    return Err(error);
                }
                // The provider refused the address itself (no such mailbox): a hard bounce, told
                // at once. Retrying can't help, and nothing is sent to it again.
                let bounce = Bounce {
                    address: to,
                    message_id: None,
                    severity: Severity::Hard,
                };
                bounces::apply(&bounce, &log.address_hash.clone(), Some(log), "provider").await
            }
        }
    }
}

impl Mailable for DeliverEmail {
    fn build(&self) -> laravel::Result<Message> {
        let mut message = Message::new()
            .subject(&self.subject)
            .html(self.html.as_str())
            .text(self.text.as_str());
        if crate::is_email(&self.from_address) {
            message = match self.from_name.is_empty() {
                true => message.from(self.from_address.as_str()),
                false => message.from((self.from_address.as_str(), self.from_name.as_str())),
            };
        }
        if crate::is_email(&self.reply_to) {
            message = message.reply_to(self.reply_to.as_str());
        }
        if let Some(url) = &self.unsubscribe_url {
            message = message
                .header("List-Unsubscribe", format!("<{url}>"))
                .header("List-Unsubscribe-Post", "List-Unsubscribe=One-Click");
        }
        Ok(message)
    }
}

#[cfg(test)]
mod tests {
    use super::plain_text;

    #[test]
    fn the_text_part_keeps_addresses_as_they_are() {
        let html = r#"<html><head><title>Hi</title><style>p { color: red }</style></head><body>
            <div><p>Hello <b>Ada</b>, here_is your link.</p>
            <p><a href="https://example.test/verify/5?expires=1&amp;signature=a_b">Confirm email address</a></p>
            <p>Or paste <a href="https://example.test/x_y">https://example.test/x_y</a></p>
            <table><tr><td>Write to <a href="mailto:help@example.test">help@example.test</a></td></tr></table></div>
            </body></html>"#;

        assert_eq!(
            plain_text(html),
            "Hello Ada, here_is your link.\n\nConfirm email address: https://example.test/verify/5?expires=1&signature=a_b\n\nOr paste https://example.test/x_y\n\nWrite to help@example.test"
        );
    }
}
