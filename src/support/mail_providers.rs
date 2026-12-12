//! Email through providers chosen in the admin (Admin → Settings → Email), without touching
//! `.env`. The app's default mailer is `cms` (wired up in `app.rs`): while providers are saved, it
//! sends through the main one, and through the backups in order when it can't (a rate limit, an
//! outage, a rejected key); otherwise it hands each email to the mailer `.env` names
//! (`MAIL_MAILER`), kept as `env`, so nothing changes until someone picks a provider.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use laravel::config::mail::{Mail, MailerConfig};
use laravel::http::client;
use laravel::mail::{Address, Attachment, Email, Mailable, Message, SentMessage, Transport};
use serde_json::{Map, Value, json};

use crate::models::MailSetting;
use crate::support::core_mail::{self, CoreMail, Restyled};

/// The mailer `.env` chose, kept under this name for when no provider is saved.
pub const ENV_MAILER: &str = "env";
/// The app's default mailer: the saved provider, or [`ENV_MAILER`].
pub const MAILER: &str = "cms";

/// `(value, label)` of the providers an admin can choose.
pub const PROVIDERS: [(&str, &str); 6] = [
    ("resend", "Resend"),
    ("postmark", "Postmark"),
    ("mailgun", "Mailgun"),
    ("sendgrid", "SendGrid"),
    ("brevo", "Brevo"),
    ("smtp", "SMTP server"),
];

/// How long a process trusts what it read: a worker picks up a change within this time.
const FRESH_FOR: Duration = Duration::from_secs(30);
/// How long a provider that failed is passed over while a backup is available.
const REST_FOR: Duration = Duration::from_secs(5 * 60);
/// SMTP replies that refuse the recipient itself: no such mailbox, not allowed, a bad address.
const REFUSED_RECIPIENT_CODES: [&str; 3] = ["550", "551", "553"];
/// Postmark's error codes for an invalid address and for a recipient it has deactivated.
const POSTMARK_REFUSED_RECIPIENT: [i64; 2] = [300, 406];

/// The provider refused the recipient for good, such as an SMTP `550` for a mailbox that doesn't
/// exist: no other attempt or provider can deliver to that address.
#[derive(Debug)]
pub struct RecipientRefused(pub String);

impl fmt::Display for RecipientRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RecipientRefused {}

/// Whether sending failed because the provider refused the recipient for good.
pub fn recipient_refused(error: &laravel::Error) -> bool {
    error.chain().any(|source| source.is::<RecipientRefused>())
}

fn refused_recipient(message: String) -> laravel::Error {
    laravel::Error::new(500, RecipientRefused(message))
}

/// Makes `cms` the default mailer, keeping `.env`'s choice as `env`.
pub fn configure(mail: &mut Mail) {
    // Configured again (a test app built from another's config): `env` is set already.
    if mail.default == MAILER {
        return;
    }
    if let Some(chosen) = mail.mailers.get(&mail.default).cloned() {
        mail.mailers.insert(ENV_MAILER.to_owned(), chosen);
        mail.add_mailer(MAILER, MailerConfig::custom(MAILER));
        mail.default = MAILER.to_owned();
    }
}

/// A saved provider with its secret, as the transport uses it.
#[derive(Clone)]
pub struct Provider {
    pub setting: MailSetting,
    pub secret: String,
}

type Providers = Vec<Arc<Provider>>;

/// What this application read last and when, and which providers failed lately (registered in
/// `app.rs`).
#[derive(Default)]
pub struct Saved {
    read: Mutex<Option<(Instant, Providers)>>,
    resting: Mutex<HashMap<u64, Instant>>,
}

/// The providers saved in the admin, the main one first; read from the database at most every 30
/// seconds.
pub async fn saved() -> laravel::Result<Providers> {
    let cache = laravel::resolve::<Saved>().await?;
    if let Some((read_at, providers)) = cache.read.lock().expect("not poisoned").as_ref()
        && read_at.elapsed() < FRESH_FOR
    {
        return Ok(providers.clone());
    }
    let providers: Providers = MailSetting::query()
        .order_by(MailSetting::position.asc())
        .order_by(MailSetting::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|setting| {
            let secret = setting
                .secret
                .as_ref()
                .map(|secret| secret.as_ref().to_owned())
                .unwrap_or_default();
            Arc::new(Provider { setting, secret })
        })
        .collect();
    *cache.read.lock().expect("not poisoned") = Some((Instant::now(), providers.clone()));
    Ok(providers)
}

/// Forgets what this process read, and which providers failed, after a change in the admin.
pub async fn forget() -> laravel::Result<()> {
    let cache = laravel::resolve::<Saved>().await?;
    *cache.read.lock().expect("not poisoned") = None;
    cache.resting.lock().expect("not poisoned").clear();
    Ok(())
}

tokio::task_local! {
    /// Set by the admin's test email: send through this provider only.
    static ONLY: u64;
}

/// Runs `send` with email going through the saved provider `id` alone, without falling back.
pub async fn only_through<T>(id: u64, send: impl Future<Output = T>) -> T {
    ONLY.scope(id, send).await
}

/// Sends through the providers in order, from the first that hasn't failed lately: a provider
/// that fails rests for a while, and the next one takes the email at once. A refused recipient
/// isn't the provider's fault, so it ends there.
async fn send_through(providers: Providers, only: Option<u64>, email: &Email) -> laravel::Result<SentMessage> {
    let cache = laravel::resolve::<Saved>().await?;
    let mut order: Providers = match only {
        Some(id) => providers
            .into_iter()
            .filter(|provider| provider.setting.id == id)
            .collect(),
        None => providers,
    };
    {
        let mut resting = cache.resting.lock().expect("not poisoned");
        resting.retain(|_, since| since.elapsed() < REST_FOR);
        // Stable: the providers that are up keep their order, then the resting ones keep theirs.
        order.sort_by_key(|provider| resting.contains_key(&provider.setting.id));
    }

    let mut last = None;
    for provider in order {
        match provider.send(email).await {
            Ok(sent) => {
                cache.resting.lock().expect("not poisoned").remove(&provider.setting.id);
                return Ok(sent);
            }
            Err(error) if recipient_refused(&error) || only.is_some() => return Err(error),
            Err(error) => {
                tracing::warn!(provider = %provider.setting.provider, %error, "the email provider couldn't send; trying the next one");
                cache
                    .resting
                    .lock()
                    .expect("not poisoned")
                    .insert(provider.setting.id, Instant::now());
                last = Some(error);
            }
        }
    }
    Err(last.unwrap_or_else(|| laravel::Error::msg("no email provider to send with")))
}

/// The `cms` mailer's transport.
pub struct CmsTransport;

impl Transport for CmsTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        // A task of its own, with a fresh stack: an email sent from inside a request already sits
        // deep in one, too deep in a debug build for a database read and a second mail pipeline.
        let email = email.clone();
        let only = ONLY.try_with(|id| *id).ok();
        laravel::task::spawn(async move {
            // An account email: sent again, restyled by a module or as built, without its marker.
            if let Some(core) = CoreMail::of(&email) {
                let restyled = core_mail::restyle(&core).await;
                let message = message(&email, restyled).await?;
                let resend = async { laravel::mail::mailer(MAILER).send(Forward(message)).await };
                return match only {
                    Some(id) => only_through(id, resend).await,
                    None => resend.await,
                };
            }
            let providers = saved().await?;
            if providers.is_empty() {
                let message = message(&email, None).await?;
                return laravel::mail::mailer(ENV_MAILER).send(Forward(message)).await;
            }
            send_through(providers, only, &email).await
        })
        .await?
    }
}

/// An email already rendered, sent again through another mailer.
struct Forward(Message);

impl Mailable for Forward {
    fn build(&self) -> laravel::Result<Message> {
        Ok(self.0.clone())
    }
}

/// `email` as a message to send again, with `restyled`'s subject and body in place of its own.
async fn message(email: &Email, restyled: Option<Restyled>) -> laravel::Result<Message> {
    let mut message = Message::new()
        .from(email.from().clone())
        .to(email.to().to_vec())
        .cc(email.cc().to_vec())
        .bcc(email.bcc().to_vec())
        .reply_to(email.reply_to().to_vec());
    match restyled {
        Some(restyled) => {
            message = message
                .subject(restyled.subject)
                .html(restyled.html)
                .text(restyled.text);
        }
        None => {
            message = message.subject(email.subject());
            if let Some(html) = email.html() {
                message = message.html(html.to_owned());
            }
            if let Some(text) = email.text() {
                message = message.text(text.to_owned());
            }
        }
    }
    for (name, value) in email.headers() {
        if !name.eq_ignore_ascii_case(core_mail::HEADER) {
            message = message.header(name, value);
        }
    }
    for (name, value) in email.tags() {
        message = message.tag(name, value);
    }
    for attachment in email.attachments() {
        let copy = Attachment::from_bytes(attachment.bytes().await?, attachment.file_name())
            .content_type(attachment.mime_type());
        message = match attachment.content_id() {
            Some(id) => message.embed(id, copy),
            None => message.attach(copy),
        };
    }
    Ok(message)
}

impl Provider {
    /// The sender: the one saved here in place of `.env`'s, unless the email chose its own.
    fn from(&self, email: &Email) -> Address {
        let default = &laravel::config().mail.from;
        if self.setting.from_address.is_empty() || email.from().email() != default.email() {
            return email.from().clone();
        }
        let address = Address::new(&self.setting.from_address);
        match self.setting.from_name.as_str() {
            "" => address,
            name => address.with_name(name),
        }
    }

    pub async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let from = self.from(email);
        match self.setting.provider.as_str() {
            "resend" => self.resend(email, &from).await,
            "postmark" => self.postmark(email, &from).await,
            "mailgun" => self.mailgun(email, &from).await,
            "sendgrid" => self.sendgrid(email, &from).await,
            "brevo" => self.brevo(email, &from).await,
            "smtp" => self.smtp(email, &from).await,
            other => Err(laravel::Error::msg(format!("unknown email provider `{other}`"))),
        }
    }

    async fn resend(&self, email: &Email, from: &Address) -> laravel::Result<SentMessage> {
        let mut body = json!({
            "from": from.to_string(),
            "to": strings(email.to()),
            "subject": email.subject(),
        });
        let fields = body.as_object_mut().expect("an object");
        for (field, list) in [("cc", email.cc()), ("bcc", email.bcc()), ("reply_to", email.reply_to())] {
            if !list.is_empty() {
                fields.insert(field.into(), strings(list).into());
            }
        }
        insert_body(fields, email, "html", "text");
        if !email.headers().is_empty() {
            fields.insert("headers".into(), header_map(email).into());
        }
        let mut attachments = Vec::new();
        for attachment in email.attachments() {
            let mut entry = json!({
                "filename": attachment.file_name(),
                "content_type": attachment.mime_type(),
                "content": STANDARD.encode(attachment.bytes().await?),
            });
            if let Some(id) = attachment.content_id() {
                entry["content_id"] = id.into();
            }
            attachments.push(entry);
        }
        if !attachments.is_empty() {
            fields.insert("attachments".into(), attachments.into());
        }

        let response = client::post("https://api.resend.com/emails")
            .token(&self.secret)
            .header("Idempotency-Key", email.id())
            .json(body)
            .await?
            .ensure_successful()?;
        Ok(SentMessage::new(id_in(&response.json()?, "id")))
    }

    async fn postmark(&self, email: &Email, from: &Address) -> laravel::Result<SentMessage> {
        let mut body = json!({
            "From": from.to_string(),
            "To": strings(email.to()).join(","),
            "Subject": email.subject(),
            "MessageStream": "outbound",
        });
        let fields = body.as_object_mut().expect("an object");
        for (field, list) in [("Cc", email.cc()), ("Bcc", email.bcc()), ("ReplyTo", email.reply_to())] {
            if !list.is_empty() {
                fields.insert(field.into(), strings(list).join(",").into());
            }
        }
        insert_body(fields, email, "HtmlBody", "TextBody");
        let headers: Vec<Value> = email
            .headers()
            .iter()
            .map(|(name, value)| json!({ "Name": name, "Value": value }))
            .collect();
        if !headers.is_empty() {
            fields.insert("Headers".into(), headers.into());
        }
        let mut attachments = Vec::new();
        for attachment in email.attachments() {
            let mut entry = json!({
                "Name": attachment.file_name(),
                "ContentType": attachment.mime_type(),
                "Content": STANDARD.encode(attachment.bytes().await?),
            });
            if let Some(id) = attachment.content_id() {
                entry["ContentID"] = format!("cid:{id}").into();
            }
            attachments.push(entry);
        }
        if !attachments.is_empty() {
            fields.insert("Attachments".into(), attachments.into());
        }

        let response = client::post("https://api.postmarkapp.com/email")
            .header("X-Postmark-Server-Token", &self.secret)
            .accept_json()
            .json(body)
            .await?;
        if response.status() == 422 {
            let answer: Value = response.json().unwrap_or_default();
            let code = answer.get("ErrorCode").and_then(Value::as_i64).unwrap_or_default();
            if POSTMARK_REFUSED_RECIPIENT.contains(&code) {
                return Err(refused_recipient(format!(
                    "Postmark refused the recipient: {}",
                    id_in(&answer, "Message")
                )));
            }
        }
        let response = response.ensure_successful()?;
        Ok(SentMessage::new(id_in(&response.json()?, "MessageID")))
    }

    async fn mailgun(&self, email: &Email, from: &Address) -> laravel::Result<SentMessage> {
        let host = match self.setting.region.as_str() {
            "eu" => "api.eu.mailgun.net",
            _ => "api.mailgun.net",
        };
        let mut form: Vec<(String, String)> = vec![
            ("from".into(), from.to_string()),
            ("to".into(), strings(email.to()).join(",")),
            ("subject".into(), email.subject().to_owned()),
        ];
        for (field, list) in [
            ("cc", email.cc()),
            ("bcc", email.bcc()),
            ("h:Reply-To", email.reply_to()),
        ] {
            if !list.is_empty() {
                form.push((field.into(), strings(list).join(",")));
            }
        }
        if let Some(html) = email.html() {
            form.push(("html".into(), html.to_owned()));
        }
        if let Some(text) = email.text() {
            form.push(("text".into(), text.to_owned()));
        }
        for (name, value) in email.headers() {
            form.push((format!("h:{name}"), value.clone()));
        }

        let mut request = client::post(format!("https://{host}/v3/{}/messages", self.setting.domain))
            .basic_auth("api", &self.secret)
            .form(form);
        for attachment in email.attachments() {
            let field = if attachment.content_id().is_some() {
                "inline"
            } else {
                "attachment"
            };
            let file = client::Attachment::from_data(attachment.bytes().await?, attachment.file_name())
                .mime(attachment.mime_type());
            request = request.attach(field, file);
        }
        let response = request.await?.ensure_successful()?;
        Ok(SentMessage::new(id_in(&response.json()?, "id")))
    }

    async fn sendgrid(&self, email: &Email, from: &Address) -> laravel::Result<SentMessage> {
        let mut personalization = json!({ "to": people(email.to(), "email") });
        for (field, list) in [("cc", email.cc()), ("bcc", email.bcc())] {
            if !list.is_empty() {
                personalization[field] = people(list, "email").into();
            }
        }
        // SendGrid wants the plain text before the HTML.
        let mut content = Vec::new();
        if let Some(text) = email.text() {
            content.push(json!({ "type": "text/plain", "value": text }));
        }
        if let Some(html) = email.html() {
            content.push(json!({ "type": "text/html", "value": html }));
        }
        let mut body = json!({
            "personalizations": [personalization],
            "from": person(from, "email"),
            "subject": email.subject(),
            "content": content,
        });
        let fields = body.as_object_mut().expect("an object");
        if !email.reply_to().is_empty() {
            fields.insert("reply_to_list".into(), people(email.reply_to(), "email").into());
        }
        if !email.headers().is_empty() {
            fields.insert("headers".into(), header_map(email).into());
        }
        let mut attachments = Vec::new();
        for attachment in email.attachments() {
            let mut entry = json!({
                "filename": attachment.file_name(),
                "type": attachment.mime_type(),
                "content": STANDARD.encode(attachment.bytes().await?),
            });
            if let Some(id) = attachment.content_id() {
                entry["disposition"] = "inline".into();
                entry["content_id"] = id.into();
            }
            attachments.push(entry);
        }
        if !attachments.is_empty() {
            fields.insert("attachments".into(), attachments.into());
        }

        let response = client::post("https://api.sendgrid.com/v3/mail/send")
            .token(&self.secret)
            .json(body)
            .await?
            .ensure_successful()?;
        Ok(SentMessage::new(response.header("x-message-id").unwrap_or_default()))
    }

    async fn brevo(&self, email: &Email, from: &Address) -> laravel::Result<SentMessage> {
        let mut body = json!({
            "sender": person(from, "email"),
            "to": people(email.to(), "email"),
            "subject": email.subject(),
        });
        let fields = body.as_object_mut().expect("an object");
        for (field, list) in [("cc", email.cc()), ("bcc", email.bcc())] {
            if !list.is_empty() {
                fields.insert(field.into(), people(list, "email").into());
            }
        }
        if let Some(reply_to) = email.reply_to().first() {
            fields.insert("replyTo".into(), person(reply_to, "email"));
        }
        insert_body(fields, email, "htmlContent", "textContent");
        if !email.headers().is_empty() {
            fields.insert("headers".into(), header_map(email).into());
        }
        let mut attachments = Vec::new();
        for attachment in email.attachments() {
            attachments.push(json!({
                "name": attachment.file_name(),
                "content": STANDARD.encode(attachment.bytes().await?),
            }));
        }
        if !attachments.is_empty() {
            fields.insert("attachment".into(), attachments.into());
        }

        let response = client::post("https://api.brevo.com/v3/smtp/email")
            .header("api-key", &self.secret)
            .accept_json()
            .json(body)
            .await?
            .ensure_successful()?;
        Ok(SentMessage::new(id_in(&response.json()?, "messageId")))
    }

    async fn smtp(&self, email: &Email, from: &Address) -> laravel::Result<SentMessage> {
        use lettre::message::{Mailbox, MultiPart, SinglePart, header::ContentType};
        use lettre::transport::smtp::authentication::Credentials;
        use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};

        let fail = |error: &dyn std::fmt::Display| laravel::Error::msg(format!("SMTP: {error}"));
        let mailbox = |address: &Address| -> laravel::Result<Mailbox> {
            address.to_string().parse().map_err(|error| fail(&error))
        };

        let mut builder = lettre::Message::builder()
            .message_id(Some(format!("<{}@{}>", email.id(), self.setting.host)))
            .from(mailbox(from)?)
            .subject(email.subject());
        for address in email.to() {
            builder = builder.to(mailbox(address)?);
        }
        for address in email.cc() {
            builder = builder.cc(mailbox(address)?);
        }
        for address in email.bcc() {
            builder = builder.bcc(mailbox(address)?);
        }
        for address in email.reply_to() {
            builder = builder.reply_to(mailbox(address)?);
        }

        let mut alternative = MultiPart::alternative().build();
        if let Some(text) = email.text() {
            alternative = alternative.singlepart(SinglePart::plain(text.to_owned()));
        }
        if let Some(html) = email.html() {
            alternative = alternative.singlepart(SinglePart::html(html.to_owned()));
        }
        let mut mixed = MultiPart::mixed().multipart(alternative);
        for attachment in email.attachments() {
            let kind = ContentType::parse(attachment.mime_type()).unwrap_or(ContentType::TEXT_PLAIN);
            let bytes = attachment.bytes().await?.to_vec();
            let part = match attachment.content_id() {
                Some(id) => lettre::message::Attachment::new_inline(id.to_owned()).body(bytes, kind),
                None => lettre::message::Attachment::new(attachment.file_name().to_owned()).body(bytes, kind),
            };
            mixed = mixed.singlepart(part);
        }
        let message = builder.multipart(mixed).map_err(|error| fail(&error))?;

        let port = u16::try_from(self.setting.port).unwrap_or(587);
        let transport = match self.setting.encryption.as_str() {
            "tls" => AsyncSmtpTransport::<Tokio1Executor>::relay(&self.setting.host),
            _ => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&self.setting.host),
        }
        .map_err(|error| fail(&error))?
        .port(port)
        .timeout(Some(Duration::from_secs(20)));
        let transport = match self.setting.username.as_str() {
            "" => transport,
            username => transport.credentials(Credentials::new(username.to_owned(), self.secret.clone())),
        }
        .build();

        transport.send(message).await.map_err(|error| {
            let code = error.status().map(|code| code.to_string()).unwrap_or_default();
            match error.is_permanent() && REFUSED_RECIPIENT_CODES.contains(&code.as_str()) {
                true => refused_recipient(format!("SMTP: {error}")),
                false => fail(&error),
            }
        })?;
        Ok(SentMessage::new(email.id()))
    }
}

fn strings(addresses: &[Address]) -> Vec<String> {
    addresses.iter().map(ToString::to_string).collect()
}

fn person(address: &Address, key: &str) -> Value {
    let mut value = json!({ key: address.email() });
    if let Some(name) = address.name() {
        value["name"] = name.into();
    }
    value
}

fn people(addresses: &[Address], key: &str) -> Vec<Value> {
    addresses.iter().map(|address| person(address, key)).collect()
}

fn header_map(email: &Email) -> Map<String, Value> {
    email
        .headers()
        .iter()
        .map(|(name, value)| (name.clone(), value.clone().into()))
        .collect()
}

fn insert_body(fields: &mut Map<String, Value>, email: &Email, html_key: &str, text_key: &str) {
    if let Some(html) = email.html() {
        fields.insert(html_key.into(), html.into());
    }
    if let Some(text) = email.text() {
        fields.insert(text_key.into(), text.into());
    }
}

fn id_in(body: &Value, key: &str) -> String {
    body.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}
