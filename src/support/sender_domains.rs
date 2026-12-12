//! Whether the domain email is sent from has the DNS records Gmail, Yahoo and most mail servers
//! expect of a sender: SPF, DKIM and DMARC. Shown under Admin → Settings → Email delivery.
//!
//! Records are looked up over DNS over HTTPS, so the check needs nothing but outgoing HTTPS. Only
//! the domain's name goes to the resolver; its records are public anyway.

use laravel::http::client;
use laravel::prelude::*;
use serde::Serialize;
use serde_json::Value;

/// The resolver asked: Cloudflare's JSON API for DNS over HTTPS.
const RESOLVER: &str = "https://cloudflare-dns.com/dns-query";

/// `TXT` in DNS answers.
const TXT: u64 = 16;

/// What was found for one kind of record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// The record is there.
    Found,
    /// It isn't, and should be.
    Missing,
    /// The check couldn't tell: the resolver didn't answer, or the provider's DKIM selector isn't
    /// one this check knows.
    Unknown,
}

/// One kind of record: where it was looked for, what was found and what to do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Record {
    pub status: Status,
    /// The names looked up, such as `_dmarc.example.com`.
    pub names: Vec<String>,
    /// The record found, as published.
    pub value: Option<String>,
}

/// The three checks for one domain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DomainCheck {
    pub domain: String,
    pub spf: Record,
    pub dkim: Record,
    pub dmarc: Record,
}

impl DomainCheck {
    /// Whether email from the domain meets Gmail's and Yahoo's rules for bulk senders: DKIM and
    /// DMARC (SPF is often on the provider's own return-path domain instead).
    pub fn ready_for_bulk(&self) -> bool {
        self.dkim.status != Status::Missing && self.dmarc.status != Status::Missing
    }
}

/// The domain of `address`, lowercased, if it has one.
pub fn domain_of(address: &str) -> Option<String> {
    let (_, domain) = address.trim().rsplit_once('@')?;
    let domain = domain
        .trim_end_matches('>')
        .trim()
        .trim_end_matches('.')
        .to_ascii_lowercase();
    (domain.contains('.')
        && domain
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.'))
    .then_some(domain)
}

/// The domain email goes out from and the provider sending it: `from` when the sender chose an
/// address, else the main provider's From address, else the server's (`MAIL_FROM_ADDRESS`).
pub async fn main_sender(from: Option<&str>) -> laravel::Result<(Option<String>, String)> {
    let main = crate::support::mail_providers::saved().await?.into_iter().next();
    let provider = main
        .as_ref()
        .map_or("smtp".to_owned(), |main| main.setting.provider.clone());
    let address = match (from.filter(|from| !from.trim().is_empty()), &main) {
        (Some(from), _) => from.to_owned(),
        (None, Some(main)) if !main.setting.from_address.is_empty() => main.setting.from_address.clone(),
        _ => laravel::config().mail.from.email().to_owned(),
    };
    Ok((domain_of(&address), provider))
}

/// The DKIM selectors `provider` signs with, as far as they're fixed. Postmark's change per key,
/// so they can't be guessed.
fn selectors(provider: &str) -> &'static [&'static str] {
    match provider {
        "resend" => &["resend"],
        "mailgun" => &["mx", "smtp", "k1", "krs", "mailo", "pic"],
        "sendgrid" => &["s1", "s2"],
        "brevo" => &["brevo1", "brevo2", "mail"],
        "postmark" => &[],
        _ => &[
            "default",
            "dkim",
            "mail",
            "google",
            "selector1",
            "selector2",
            "k1",
            "s1",
        ],
    }
}

/// Looks up SPF, DKIM and DMARC for `domain`, sending through `provider` (`resend`, `smtp`, …).
pub async fn check(domain: &str, provider: &str) -> DomainCheck {
    let spf_name = domain.to_owned();
    let dmarc_name = format!("_dmarc.{domain}");
    let spf = lookup(&spf_name, "v=spf1").await;
    let dmarc = lookup(&dmarc_name, "v=dmarc1").await;

    let names: Vec<String> = selectors(provider)
        .iter()
        .map(|selector| format!("{selector}._domainkey.{domain}"))
        .collect();
    let mut dkim = Record {
        status: Status::Unknown,
        names: names.clone(),
        value: None,
    };
    let mut answered = false;
    for name in &names {
        match lookup(name, "v=dkim1").await {
            Lookup::Found(value) => {
                dkim = Record {
                    status: Status::Found,
                    names: vec![name.clone()],
                    value: Some(value),
                };
                break;
            }
            Lookup::Missing => answered = true,
            Lookup::Failed => {}
        }
    }
    if dkim.status == Status::Unknown && answered && provider != "smtp" {
        dkim.status = Status::Missing;
    }

    DomainCheck {
        domain: domain.to_owned(),
        spf: spf.into_record(spf_name),
        dkim,
        dmarc: dmarc.into_record(dmarc_name),
    }
}

enum Lookup {
    Found(String),
    Missing,
    Failed,
}

impl Lookup {
    fn into_record(self, name: String) -> Record {
        let (status, value) = match self {
            Lookup::Found(value) => (Status::Found, Some(value)),
            Lookup::Missing => (Status::Missing, None),
            Lookup::Failed => (Status::Unknown, None),
        };
        Record {
            status,
            names: vec![name],
            value,
        }
    }
}

/// The `TXT` record at `name` that starts with `prefix` (case aside).
async fn lookup(name: &str, prefix: &str) -> Lookup {
    // `name` is a checked domain name with fixed prefixes: nothing in it needs escaping.
    let Ok(response) = client::get(format!("{RESOLVER}?type=TXT&name={name}"))
        .header("accept", "application/dns-json")
        .timeout(5.seconds())
        .await
    else {
        return Lookup::Failed;
    };
    if !response.successful() {
        return Lookup::Failed;
    }
    let Ok(answer) = serde_json::from_str::<Value>(&response.text()) else {
        return Lookup::Failed;
    };
    // 0 is an answer, 3 is "no such name"; anything else is the resolver failing.
    match answer["Status"].as_u64() {
        Some(0 | 3) => {}
        _ => return Lookup::Failed,
    }
    answer["Answer"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|record| record["type"].as_u64() == Some(TXT))
        .filter_map(|record| record["data"].as_str())
        .map(unquote)
        .find(|text| text.to_ascii_lowercase().starts_with(prefix))
        .map_or(Lookup::Missing, Lookup::Found)
}

/// A `TXT` record as one string: DNS splits long ones into quoted pieces.
fn unquote(data: &str) -> String {
    let data = data.trim();
    if !data.starts_with('"') {
        return data.to_owned();
    }
    data.split('"')
        .enumerate()
        .filter(|(index, _)| index % 2 == 1)
        .map(|(_, piece)| piece)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mail_sender_domains_come_from_addresses() {
        assert_eq!(domain_of("News <news@Example.COM>").as_deref(), Some("example.com"));
        assert_eq!(domain_of("hello@mail.example.org").as_deref(), Some("mail.example.org"));
        assert_eq!(domain_of("nobody"), None);
        assert_eq!(domain_of("x@localhost"), None);
        assert_eq!(domain_of("x@exa mple.com"), None);
    }

    #[test]
    fn mail_long_txt_records_are_joined() {
        assert_eq!(unquote(r#""v=DKIM1; k=rsa; " "p=MIGf""#), "v=DKIM1; k=rsa; p=MIGf");
        assert_eq!(unquote("v=spf1 -all"), "v=spf1 -all");
    }
}
