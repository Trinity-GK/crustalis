//! Who carries the texts. `laravel` is the framework's own SMS (Telnyx, or the log while
//! `SMS_SENDER=log`); `twilio` and `vonage` are called here, from a queued job, since the framework
//! has no senders for them.

use laravel::http::client;
use laravel::queue::{Queueable, job};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::SmsConfig;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Laravel,
    Twilio,
    Vonage,
}

impl Provider {
    pub fn of(config: &SmsConfig) -> Self {
        match config.provider.as_str() {
            "twilio" => Self::Twilio,
            "vonage" => Self::Vonage,
            _ => Self::Laravel,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Laravel => "laravel",
            Self::Twilio => "twilio",
            Self::Vonage => "vonage",
        }
    }
}

/// Hands one text to the provider, through the queue.
pub async fn deliver(to: &str, body: &str) -> laravel::Result<()> {
    let config = laravel::config();
    let sms = config.section::<SmsConfig>();
    match Provider::of(sms) {
        Provider::Laravel => laravel::sms::to(to).queue(body.to_owned()).await.map(|_| ()),
        provider => {
            // The job is stored until a worker runs it; a sign-in style code mustn't sit there in
            // the clear.
            Deliver {
                provider,
                to: to.to_owned(),
                body: laravel::crypt::encrypt_string(body)?,
            }
            .dispatch()
            .await
            .map(|_| ())
        }
    }
}

#[derive(Queueable)]
pub struct Deliver {
    pub provider: Provider,
    pub to: String,
    /// Encrypted with the app key.
    pub body: String,
}

#[job]
impl Deliver {
    async fn handle(self) -> laravel::Result<()> {
        let body = laravel::crypt::decrypt_string(&self.body)?;
        let config = laravel::config();
        let sms = config.section::<SmsConfig>();
        let from = config.sms.from.clone().unwrap_or_default();
        match self.provider {
            Provider::Twilio => twilio(sms, &from, &self.to, &body).await,
            Provider::Vonage => vonage(sms, &from, &self.to, &body).await,
            Provider::Laravel => laravel::sms::to(self.to.as_str()).send(body).await.map(|_| ()),
        }
    }
}

/// Twilio's Messages resource: a form post with the account's SID and auth token.
pub async fn twilio(config: &SmsConfig, from: &str, to: &str, body: &str) -> laravel::Result<()> {
    let url = format!(
        "https://api.twilio.com/2010-04-01/Accounts/{}/Messages.json",
        config.twilio_account_sid
    );
    let response = client::post(url)
        .basic_auth(&config.twilio_account_sid, &config.twilio_auth_token)
        .form([("To", to), ("From", from), ("Body", body)])
        .await?;
    if !response.successful() {
        return Err(laravel::Error::msg(format!(
            "Twilio refused the text: {}",
            response.status()
        )));
    }
    Ok(())
}

/// Vonage's SMS API: a form post with the key and secret. It answers 200 either way, with a status
/// per message part, `0` when accepted.
pub async fn vonage(config: &SmsConfig, from: &str, to: &str, body: &str) -> laravel::Result<()> {
    let response = client::post("https://rest.nexmo.com/sms/json")
        .form([
            ("api_key", config.vonage_api_key.as_str()),
            ("api_secret", config.vonage_api_secret.as_str()),
            ("from", from.trim_start_matches('+')),
            ("to", to.trim_start_matches('+')),
            ("text", body),
            ("type", "unicode"),
        ])
        .await?;
    let answer: Value = response.json().unwrap_or(Value::Null);
    let refused = answer["messages"]
        .as_array()
        .is_none_or(|parts| parts.iter().any(|part| part["status"].as_str() != Some("0")));
    if !response.successful() || refused {
        let reason = answer["messages"][0]["error-text"].as_str().unwrap_or("no answer");
        return Err(laravel::Error::msg(format!("Vonage refused the text: {reason}")));
    }
    Ok(())
}
