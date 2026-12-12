//! Bounces and spam complaints, from the mail provider's webhooks (`/email/webhooks/{provider}`)
//! or the SMTP bounce mailbox (`mailbox`). A hard bounce or a complaint suppresses the address for
//! all email; soft bounces do once there are as many in 30 days as the site's setting says.
//!
//! Mail providers are chosen for the whole installation, and each (the main one and every backup)
//! has its own webhook secret, so a report may reach any site's host: it's recorded on the site of
//! the email it's about.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use laravel::model::update;
use laravel::prelude::*;
use serde_json::Value;
use sha2::Sha256;

use crate::models::{Send, Suppression, WebhookSecret};
use crate::sending::{address_hash, message_id};
use cms_kernel::support::sites;

/// Providers whose reports are older than this are refused, so a captured request can't be replayed later.
const TOLERANCE_SECONDS: i64 = 5 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// The address doesn't take email: suppressed at once.
    Hard,
    /// A full mailbox or a server that's down: counted.
    Soft,
    /// The person marked the email as spam: suppressed at once.
    Complaint,
}

/// One report: the address it's about and, when the provider says, which email.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bounce {
    pub address: String,
    pub message_id: Option<String>,
    pub severity: Severity,
}

/// Records `bounce`, reported by `source` (a provider's name or `mailbox`), on the site of the
/// email it's about, or the current site when none matches.
pub async fn record(bounce: &Bounce, source: &str) -> laravel::Result<()> {
    let hash = address_hash(&bounce.address);
    let by_id = match &bounce.message_id {
        Some(id) if !id.is_empty() => {
            Send::query()
                .filter(Send::provider_message_id.eq(message_id(id)))
                .first()
                .await?
        }
        _ => None,
    };
    let send = match by_id {
        Some(send) => Some(send),
        None => {
            Send::query()
                .filter(Send::address_hash.eq(hash.as_str()))
                .order_by(Send::id.desc())
                .first()
                .await?
        }
    };

    let here = sites::current_id();
    let site = send.as_ref().map_or(here, |send| send.site_id);
    sites::enter(site);
    let result = apply(bounce, &hash, send, source).await;
    sites::enter(here);
    result
}

pub(crate) async fn apply(bounce: &Bounce, hash: &str, send: Option<Send>, source: &str) -> laravel::Result<()> {
    let (status, reason) = match bounce.severity {
        Severity::Hard => ("bounced", "bounced"),
        Severity::Soft => ("soft_bounced", "bounced"),
        Severity::Complaint => ("complained", "complained"),
    };
    if let Some(mut send) = send {
        update!(send { status: status }).await?;
    }

    let suppress = match bounce.severity {
        Severity::Hard | Severity::Complaint => true,
        Severity::Soft => {
            let allowed = cms_kernel::modules::settings::of("email".to_owned())
                .await?
                .text("soft_bounces")
                .parse::<u64>()
                .unwrap_or(3)
                .max(1);
            let since = (laravel::now() - 30.days()).timestamp();
            let soft = Send::on_site()
                .filter(Send::address_hash.eq(hash))
                .filter(Send::status.eq("soft_bounced"))
                .filter(Send::updated_at.ge(since))
                .count()
                .await?;
            soft >= allowed
        }
    };
    if suppress {
        Suppression::add(hash, "all", reason, source).await?;
    }

    Ok(())
}

/// The providers that report bounces, as the admin's mail settings name them.
pub const PROVIDERS: [&str; 5] = ["resend", "postmark", "mailgun", "sendgrid", "brevo"];

/// A webhook request, as the provider sent it.
pub struct Delivery<'a> {
    pub header: &'a dyn Fn(&str) -> Option<String>,
    pub body: &'a [u8],
    pub now: i64,
}

/// Whether the request really comes from `provider`, checked with the secret the admin saved:
/// Resend's signing secret (`whsec_…`), Mailgun's webhook signing key, SendGrid's verification key,
/// or the password (or token) Postmark and Brevo send with each request.
pub fn verify(provider: &str, secret: &str, request: &Delivery<'_>) -> bool {
    // An empty secret would let anyone sign: an HMAC with an empty key is no secret.
    if secret.trim().is_empty() {
        return false;
    }
    let header = |name: &str| (request.header)(name).unwrap_or_default();
    match provider {
        "resend" => svix(
            secret,
            &header("svix-id"),
            &header("svix-timestamp"),
            &header("svix-signature"),
            request,
        ),
        "mailgun" => mailgun(secret, request),
        "sendgrid" => sendgrid(
            secret,
            &header("x-twilio-email-event-webhook-signature"),
            &header("x-twilio-email-event-webhook-timestamp"),
            request,
        ),
        "postmark" | "brevo" => password(secret, &header("authorization")),
        _ => false,
    }
}

fn recent(timestamp: &str, now: i64) -> bool {
    timestamp
        .trim()
        .parse::<i64>()
        .is_ok_and(|at| (now - at).abs() <= TOLERANCE_SECONDS)
}

fn hmac_sha256(key: &[u8], parts: &[&[u8]]) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts keys of any length");
    for part in parts {
        mac.update(part);
    }
    mac
}

/// Resend signs through Svix: `v1,<base64 HMAC>` of `id.timestamp.body`.
fn svix(secret: &str, id: &str, timestamp: &str, signatures: &str, request: &Delivery<'_>) -> bool {
    let Some(key) = svix_key(secret) else {
        return false;
    };
    if id.is_empty() || !recent(timestamp, request.now) {
        return false;
    }
    signatures
        .split_whitespace()
        .filter_map(|signature| signature.strip_prefix("v1,"))
        .filter_map(|signature| STANDARD.decode(signature).ok())
        .any(|signature| {
            hmac_sha256(&key, &[id.as_bytes(), b".", timestamp.as_bytes(), b".", request.body])
                .verify_slice(&signature)
                .is_ok()
        })
}

/// The key in a Svix secret (`whsec_<base64>`), if it holds one: `whsec_` alone decodes to none.
pub fn svix_key(secret: &str) -> Option<Vec<u8>> {
    STANDARD
        .decode(secret.trim().trim_start_matches("whsec_"))
        .ok()
        .filter(|key| !key.is_empty())
}

/// Mailgun signs the timestamp and a token, in the body: hex HMAC with the webhook signing key.
fn mailgun(secret: &str, request: &Delivery<'_>) -> bool {
    let Ok(body) = serde_json::from_slice::<Value>(request.body) else {
        return false;
    };
    let signature = &body["signature"];
    let (Some(timestamp), Some(token), Some(hex_signature)) = (
        signature["timestamp"].as_str(),
        signature["token"].as_str(),
        signature["signature"].as_str(),
    ) else {
        return false;
    };
    recent(timestamp, request.now)
        && hex::decode(hex_signature).is_ok_and(|expected| {
            hmac_sha256(secret.trim().as_bytes(), &[timestamp.as_bytes(), token.as_bytes()])
                .verify_slice(&expected)
                .is_ok()
        })
}

/// SendGrid signs `timestamp + body` with ECDSA (P-256); the admin saves its public key.
fn sendgrid(public_key: &str, signature: &str, timestamp: &str, request: &Delivery<'_>) -> bool {
    use p256::ecdsa::signature::Verifier;
    use p256::ecdsa::{Signature, VerifyingKey};
    use p256::pkcs8::DecodePublicKey;

    if !recent(timestamp, request.now) {
        return false;
    }
    let Some(key) = STANDARD
        .decode(public_key.trim())
        .ok()
        .and_then(|der| VerifyingKey::from_public_key_der(&der).ok())
    else {
        return false;
    };
    let Some(signature) = STANDARD
        .decode(signature.trim())
        .ok()
        .and_then(|der| Signature::from_der(&der).ok())
    else {
        return false;
    };
    let signed = [timestamp.as_bytes(), request.body].concat();
    key.verify(&signed, &signature).is_ok()
}

/// Postmark and Brevo send credentials with each request: Basic (any user name, the secret as the
/// password) or a Bearer token.
fn password(secret: &str, authorization: &str) -> bool {
    let secret = secret.trim();
    let given = if let Some(token) = authorization.strip_prefix("Bearer ") {
        token.trim().to_owned()
    } else if let Some(basic) = authorization.strip_prefix("Basic ") {
        STANDARD
            .decode(basic.trim())
            .ok()
            .and_then(|pair| String::from_utf8(pair).ok())
            .and_then(|pair| pair.split_once(':').map(|(_, password)| password.to_owned()))
            .unwrap_or_default()
    } else {
        return false;
    };
    !secret.is_empty() && constant_time_eq::constant_time_eq(given.as_bytes(), secret.as_bytes())
}

/// The bounces and complaints in a provider's report; other events (deliveries, opens) are skipped.
pub fn parse(provider: &str, body: &[u8]) -> Vec<Bounce> {
    let Ok(json) = serde_json::from_slice::<Value>(body) else {
        return Vec::new();
    };
    let text = |value: &Value| value.as_str().map(str::to_owned);
    let bounce = |address: Option<String>, id: Option<String>, severity: Option<Severity>| {
        Some(Bounce {
            address: address?,
            message_id: id,
            severity: severity?,
        })
    };

    let found: Vec<Option<Bounce>> = match provider {
        "resend" => {
            let data = &json["data"];
            let severity = match json["type"].as_str() {
                Some("email.complained") => Some(Severity::Complaint),
                Some("email.bounced") => match data["bounce"]["type"].as_str() {
                    Some("Transient") => Some(Severity::Soft),
                    _ => Some(Severity::Hard),
                },
                _ => None,
            };
            let to = match &data["to"] {
                Value::Array(list) => list.iter().filter_map(text).collect(),
                other => text(other).into_iter().collect::<Vec<_>>(),
            };
            to.into_iter()
                .map(|address| bounce(Some(address), text(&data["email_id"]), severity))
                .collect()
        }
        "postmark" => {
            let severity = match (json["RecordType"].as_str(), json["Type"].as_str()) {
                (Some("SpamComplaint"), _) | (Some("Bounce"), Some("SpamNotification" | "SpamComplaint")) => {
                    Some(Severity::Complaint)
                }
                (Some("Bounce"), Some("HardBounce" | "BadEmailAddress" | "ManuallyDeactivated")) => {
                    Some(Severity::Hard)
                }
                (Some("Bounce"), Some("SoftBounce" | "Transient" | "DnsError" | "MailboxFull")) => Some(Severity::Soft),
                (Some("Bounce"), _) if json["Inactive"] == true => Some(Severity::Hard),
                _ => None,
            };
            vec![bounce(text(&json["Email"]), text(&json["MessageID"]), severity)]
        }
        "mailgun" => {
            let event = &json["event-data"];
            let severity = match (event["event"].as_str(), event["severity"].as_str()) {
                (Some("complained"), _) => Some(Severity::Complaint),
                (Some("failed"), Some("permanent")) => Some(Severity::Hard),
                (Some("failed"), Some("temporary")) => Some(Severity::Soft),
                _ => None,
            };
            vec![bounce(
                text(&event["recipient"]),
                text(&event["message"]["headers"]["message-id"]),
                severity,
            )]
        }
        "sendgrid" => json
            .as_array()
            .into_iter()
            .flatten()
            .map(|event| {
                let severity = match (event["event"].as_str(), event["type"].as_str()) {
                    (Some("spamreport"), _) => Some(Severity::Complaint),
                    (Some("bounce"), Some("blocked")) => Some(Severity::Soft),
                    (Some("bounce"), _) => Some(Severity::Hard),
                    _ => None,
                };
                // `sg_message_id` is the id SendGrid answered the send with, then `.filter…`.
                let id = event["sg_message_id"]
                    .as_str()
                    .and_then(|id| id.split('.').next())
                    .map(str::to_owned);
                bounce(text(&event["email"]), id, severity)
            })
            .collect(),
        "brevo" => {
            let severity = match json["event"].as_str() {
                Some("spam" | "complaint") => Some(Severity::Complaint),
                Some("hard_bounce" | "invalid_email") => Some(Severity::Hard),
                Some("soft_bounce") => Some(Severity::Soft),
                _ => None,
            };
            vec![bounce(text(&json["email"]), text(&json["message-id"]), severity)]
        }
        _ => Vec::new(),
    };

    found
        .into_iter()
        .flatten()
        .filter(|bounce| crate::is_email(&bounce.address))
        .take(100)
        .collect()
}

/// `POST /email/webhooks/{provider}`: a provider's report of bounces and complaints. Answers 404
/// until the admin saves the provider's secret, and 401 to a request it didn't sign.
pub async fn store(Params(provider): Params<String>, request: Request) -> laravel::Result<StatusCode> {
    if !PROVIDERS.contains(&provider.as_str()) {
        return Ok(StatusCode::NOT_FOUND);
    }
    let Some(secret) = WebhookSecret::of(&provider).await? else {
        return Ok(StatusCode::NOT_FOUND);
    };

    let body = request.content().map(|bytes| bytes.to_vec()).unwrap_or_default();
    let signed = {
        let header = |name: &str| request.header(name).map(str::to_owned);
        let delivery = Delivery {
            header: &header,
            body: &body,
            now: laravel::now().timestamp().as_second(),
        };
        verify(&provider, &secret, &delivery)
    };
    if !signed {
        return Ok(StatusCode::UNAUTHORIZED);
    }

    for bounce in parse(&provider, &body) {
        record(&bounce, &provider).await?;
    }

    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    fn delivery<'a>(
        headers: &'a [(&'a str, String)],
        body: &'a [u8],
    ) -> (impl Fn(&str) -> Option<String> + 'a, &'a [u8]) {
        let header = move |name: &str| {
            headers
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(name))
                .map(|(_, value)| value.clone())
        };
        (header, body)
    }

    fn checks(provider: &str, secret: &str, headers: &[(&str, String)], body: &[u8]) -> bool {
        let (header, body) = delivery(headers, body);
        verify(
            provider,
            secret,
            &Delivery {
                header: &header,
                body,
                now: NOW,
            },
        )
    }

    #[test]
    fn email_checks_resend_signatures() {
        let key = b"resend-signing-key";
        let secret = format!("whsec_{}", STANDARD.encode(key));
        let body = br#"{"type":"email.bounced","data":{"email_id":"e1","to":["ada@example.com"],"bounce":{"type":"Permanent"}}}"#;
        let sign = |timestamp: i64| {
            let signature = hmac_sha256(key, &[b"msg_1.", timestamp.to_string().as_bytes(), b".", body]).finalize();
            vec![
                ("svix-id", "msg_1".to_owned()),
                ("svix-timestamp", timestamp.to_string()),
                (
                    "svix-signature",
                    format!("v1,bm90LXRoaXM= v1,{}", STANDARD.encode(signature.into_bytes())),
                ),
            ]
        };

        assert!(checks("resend", &secret, &sign(NOW), body));
        assert!(!checks("resend", &secret, &sign(NOW - 3600), body), "too old");
        assert!(!checks("resend", &secret, &sign(NOW), b"{}"), "another body");
        assert!(!checks("resend", "whsec_b3RoZXI=", &sign(NOW), body), "another secret");
        assert!(
            svix_key("whsec_").is_none() && svix_key("").is_none(),
            "no key, no secret"
        );
        assert_eq!(
            parse("resend", body),
            vec![Bounce {
                address: "ada@example.com".into(),
                message_id: Some("e1".into()),
                severity: Severity::Hard
            }]
        );
    }

    #[test]
    fn email_checks_mailgun_signatures() {
        let signature = hex::encode(
            hmac_sha256(b"mg-key", &[NOW.to_string().as_bytes(), b"tok"])
                .finalize()
                .into_bytes(),
        );
        let body = format!(
            r#"{{"signature":{{"timestamp":"{NOW}","token":"tok","signature":"{signature}"}},"event-data":{{"event":"failed","severity":"temporary","recipient":"ada@example.com","message":{{"headers":{{"message-id":"m1@mg.example.com"}}}}}}}}"#
        );

        assert!(checks("mailgun", "mg-key", &[], body.as_bytes()));
        assert!(!checks("mailgun", "other", &[], body.as_bytes()));
        assert_eq!(parse("mailgun", body.as_bytes())[0].severity, Severity::Soft);
    }

    #[test]
    fn email_checks_sendgrid_signatures() {
        use p256::ecdsa::signature::Signer;
        use p256::ecdsa::{Signature, SigningKey};
        use p256::pkcs8::EncodePublicKey;

        let key = SigningKey::from_slice(&[7; 32]).unwrap();
        let public = STANDARD.encode(
            p256::PublicKey::from(key.verifying_key())
                .to_public_key_der()
                .unwrap()
                .as_bytes(),
        );
        let body = br#"[{"email":"ada@example.com","event":"spamreport","sg_message_id":"abc.filter1"},{"email":"bo@example.com","event":"delivered"}]"#;
        let signature: Signature = key.sign(&[NOW.to_string().as_bytes(), body.as_slice()].concat());
        let headers = vec![
            (
                "x-twilio-email-event-webhook-signature",
                STANDARD.encode(signature.to_der().as_bytes()),
            ),
            ("x-twilio-email-event-webhook-timestamp", NOW.to_string()),
        ];

        assert!(checks("sendgrid", &public, &headers, body));
        assert!(!checks("sendgrid", &public, &headers, b"[]"));
        assert_eq!(
            parse("sendgrid", body),
            vec![Bounce {
                address: "ada@example.com".into(),
                message_id: Some("abc".into()),
                severity: Severity::Complaint
            }]
        );
    }

    #[test]
    fn email_checks_the_password_postmark_and_brevo_send() {
        let basic = |pair: &str| vec![("authorization", format!("Basic {}", STANDARD.encode(pair)))];

        assert!(checks("postmark", "s3cret", &basic("postmark:s3cret"), b"{}"));
        assert!(!checks("postmark", "s3cret", &basic("postmark:wrong"), b"{}"));
        assert!(checks(
            "brevo",
            "tok",
            &[("authorization", "Bearer tok".to_owned())],
            b"{}"
        ));
        assert!(!checks("brevo", "tok", &[], b"{}"));
        assert!(!checks(
            "unknown",
            "tok",
            &[("authorization", "Bearer tok".to_owned())],
            b"{}"
        ));

        let brevo = br#"{"event":"soft_bounce","email":"ada@example.com","message-id":"<b1@smtp-relay.mailin.fr>"}"#;
        assert_eq!(parse("brevo", brevo)[0].severity, Severity::Soft);
        let delivered = br#"{"RecordType":"Delivery","Email":"ada@example.com"}"#;
        assert!(parse("postmark", delivered).is_empty());
    }
}
