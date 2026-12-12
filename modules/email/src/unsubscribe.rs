//! The unsubscribe link in marketing email that the sender didn't give one of its own: a page that
//! asks first (mail scanners open links), and the one-click `POST` mail apps send (RFC 8058).
//! Both write a suppression for the address, by hash; the link carries the hash, never the address.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use laravel::config::app::App;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use sha2::Sha256;

use crate::models::Suppression;
use cms_kernel::support::{i18n, seo, sites};

/// What an unsubscribe link stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub site_id: u64,
    pub address_hash: String,
    /// What sent the email, so "only emails like this one" can stop just that sender.
    pub source: String,
}

impl Link {
    /// The token in the link's address: the site, the hash, the sender and a signature with the
    /// application key, so nobody can make one for another address.
    pub fn token(&self) -> laravel::Result<String> {
        let source = URL_SAFE_NO_PAD.encode(&self.source);
        let signature = hex::encode(mac(&key()?, &self.signed(&source)).finalize().into_bytes());
        Ok(format!("{}.{}.{source}.{signature}", self.site_id, self.address_hash))
    }

    /// The link's token read back, if it's one this application made (with this key or a previous one).
    pub fn read(token: &str) -> Option<Link> {
        let mut parts = token.split('.');
        let (site, hash, source, signature) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
        if parts.next().is_some() || hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let link = Link {
            site_id: site.parse().ok()?,
            address_hash: hash.to_owned(),
            source: String::from_utf8(URL_SAFE_NO_PAD.decode(source).ok()?).ok()?,
        };
        let signature = hex::decode(signature).ok()?;
        keys()
            .iter()
            .any(|key| mac(key, &link.signed(source)).verify_slice(&signature).is_ok())
            .then_some(link)
    }

    /// The page's address on the link's site.
    pub async fn url(&self) -> laravel::Result<String> {
        Ok(format!(
            "{}/email/unsubscribe/{}",
            sites::url_of(self.site_id).await?,
            self.token()?
        ))
    }

    fn signed(&self, source: &str) -> [String; 4] {
        [
            "email-unsubscribe".to_owned(),
            format!("|{}", self.site_id),
            format!("|{}", self.address_hash),
            format!("|{source}"),
        ]
    }

    /// The suppression scope for "only emails like this one".
    fn this_scope(&self) -> String {
        format!("source:{}", self.source)
    }
}

pub(crate) fn key() -> laravel::Result<Vec<u8>> {
    keys()
        .into_iter()
        .next()
        .ok_or_else(|| laravel::Error::msg("APP_KEY is empty, so unsubscribe links can't be signed"))
}

pub(crate) fn mac(key: &[u8], parts: &[String]) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts keys of any length");
    for part in parts {
        mac.update(part.as_bytes());
    }
    mac
}

pub(crate) fn keys() -> Vec<Vec<u8>> {
    let config = laravel::config();
    let app = config.section::<App>();
    app.key
        .iter()
        .chain(app.previous_keys.iter())
        .filter(|key| !key.is_empty())
        .map(|key| key.as_bytes().to_vec())
        .collect()
}

#[laravel::input]
#[validate(anyone)]
pub struct Choice {
    /// `this` (only emails like this one) or `all` (all marketing email). Mail apps' one-click
    /// unsubscribe sends neither.
    #[validate(one_of("this", "all"))]
    scope: Option<String>,
}

/// Whether the site offers "only emails like this one" beside "all marketing email".
async fn offers_this() -> laravel::Result<bool> {
    Ok(cms_kernel::modules::settings::of("email".to_owned())
        .await?
        .text("unsubscribe_offers")
        != "all")
}

fn found(token: &str) -> laravel::Result<Link> {
    match Link::read(token) {
        Some(link) if link.site_id == sites::current_id() => Ok(link),
        _ => Err(laravel::abort(404)),
    }
}

/// Opening the link only asks: a click unsubscribes, so link checkers in mail filters can't.
pub async fn show(Params(token): Params<String>) -> laravel::Result<Page> {
    let link = found(&token)?;
    seo::describe(&i18n::trans("Unsubscribe"), None).await?;
    let stopped: Vec<String> = Suppression::on_site()
        .filter(Suppression::address_hash.eq(link.address_hash.as_str()))
        .pluck(Suppression::scope)
        .await?;
    let stopped = if stopped.iter().any(|scope| scope == "all" || scope == "marketing") {
        Some("all")
    } else if stopped.contains(&link.this_scope()) {
        Some("this")
    } else {
        None
    };

    Ok(inertia::render(
        "email/Unsubscribe",
        props! { token, "offersThis" => offers_this().await?, stopped },
    ))
}

/// Also the one-click unsubscribe mail apps send (`List-Unsubscribe-Post`), which stops what the
/// link offers first: emails like this one, or all marketing email when that's the only choice.
pub async fn store(Params(token): Params<String>, Valid(choice): Valid<Choice>) -> laravel::Result<Redirect> {
    let link = found(&token)?;
    let this = offers_this().await?;
    let scope = match choice.scope.as_deref() {
        Some("all") => "marketing".to_owned(),
        Some("this") if this => link.this_scope(),
        None if this => link.this_scope(),
        _ => "marketing".to_owned(),
    };
    Suppression::add(&link.address_hash, &scope, "unsubscribed", "unsubscribe").await?;
    inertia::flash("toast", "You're unsubscribed.")?;

    Ok(Redirect::to(format!("/email/unsubscribe/{token}")))
}
