//! Opens and clicks. An email that's tracked gets a 1×1 image at `/email/o/{token}` and its links
//! go through `/email/c/{token}`. Each token is signed and carries the link it redirects to, so the
//! address can't be used to redirect anywhere else. Counts only (the default) keeps how often, per
//! reference and link. Per person also keeps an [`Event`] for the send.
//!
//! Opens are an estimate: many mail apps load images for everyone (Apple Mail Privacy Protection)
//! or for no one, so clicks are the figure to trust.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::Mac;
use laravel::model::{create, update};
use laravel::prelude::*;
use sha2::{Digest, Sha256};

use crate::models::{Event, LinkCount, Send, Tracking};
use crate::unsubscribe::{key, keys, mac};
use cms_kernel::support::sites;

/// The smallest transparent GIF.
const PIXEL: &[u8] = &[
    0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 0x01, 0x00, 0x01, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff,
    0x21, 0xf9, 0x04, 0x01, 0x00, 0x00, 0x00, 0x00, 0x2c, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x02,
    0x02, 0x44, 0x01, 0x00, 0x3b,
];

/// What an open or click is counted under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    pub site_id: u64,
    /// The send, when the site tracks per person; 0 keeps nothing about who.
    pub send_id: u64,
    pub reference: String,
    /// The link a click goes on to; empty for the open image.
    pub url: String,
}

impl Mark {
    pub fn token(&self) -> laravel::Result<String> {
        let reference = URL_SAFE_NO_PAD.encode(&self.reference);
        let url = URL_SAFE_NO_PAD.encode(&self.url);
        let signature = hex::encode(mac(&key()?, &self.signed(&reference, &url)).finalize().into_bytes());
        Ok(format!(
            "{}.{}.{reference}.{url}.{signature}",
            self.site_id, self.send_id
        ))
    }

    /// The token read back, if this application signed it (with this key or a previous one).
    pub fn read(token: &str) -> Option<Mark> {
        let mut parts = token.split('.');
        let (site, send, reference, url, signature) = (
            parts.next()?,
            parts.next()?,
            parts.next()?,
            parts.next()?,
            parts.next()?,
        );
        if parts.next().is_some() {
            return None;
        }
        let mark = Mark {
            site_id: site.parse().ok()?,
            send_id: send.parse().ok()?,
            reference: String::from_utf8(URL_SAFE_NO_PAD.decode(reference).ok()?).ok()?,
            url: String::from_utf8(URL_SAFE_NO_PAD.decode(url).ok()?).ok()?,
        };
        let signature = hex::decode(signature).ok()?;
        keys()
            .iter()
            .any(|key| mac(key, &mark.signed(reference, url)).verify_slice(&signature).is_ok())
            .then_some(mark)
    }

    fn signed(&self, reference: &str, url: &str) -> [String; 5] {
        [
            "email-tracking".to_owned(),
            format!("|{}", self.site_id),
            format!("|{}", self.send_id),
            format!("|{reference}"),
            format!("|{url}"),
        ]
    }
}

/// Adds the open image and routes the email's web links through the click address. `keep` lists
/// links left alone, such as the unsubscribe link.
pub fn track(html: &str, base: &Mark, site_url: &str, keep: &[&str]) -> laravel::Result<String> {
    let html = map_links(html, |url| {
        if keep.contains(&url) || !(url.starts_with("https://") || url.starts_with("http://")) {
            return Ok(None);
        }
        let mark = Mark {
            url: url.to_owned(),
            ..base.clone()
        };
        Ok(Some(format!("{site_url}/email/c/{}", mark.token()?)))
    })?;
    let open = Mark {
        url: String::new(),
        ..base.clone()
    };
    let pixel = format!(
        r#"<img src="{site_url}/email/o/{}" width="1" height="1" alt="" style="display:block;width:1px;height:1px;border:0" />"#,
        open.token()?
    );
    Ok(match html.rfind("</body>") {
        Some(end) => format!("{}{pixel}{}", &html[..end], &html[end..]),
        None => format!("{html}{pixel}"),
    })
}

/// Adds `utm_source`, `utm_medium=email` and `utm_campaign` to links to the site, so its analytics
/// can tell visits from an email apart. Links that already have UTM tags keep theirs.
pub fn with_utm(html: &str, site_url: &str, source: &str, campaign: &str, keep: &[&str]) -> String {
    let tags = format!(
        "utm_source={}&utm_medium=email&utm_campaign={}",
        utm_value(source),
        utm_value(campaign)
    );
    map_links(html, |url| {
        let on_site =
            url == site_url || url.starts_with(&format!("{site_url}/")) || url.starts_with(&format!("{site_url}?"));
        if !on_site || keep.contains(&url) || url.contains("utm_") {
            return Ok(None);
        }
        let (address, fragment) = url
            .split_once('#')
            .map_or((url, None), |(address, fragment)| (address, Some(fragment)));
        let joiner = if address.contains('?') { '&' } else { '?' };
        Ok(Some(match fragment {
            Some(fragment) => format!("{address}{joiner}{tags}#{fragment}"),
            None => format!("{address}{joiner}{tags}"),
        }))
    })
    .unwrap_or_else(|_| html.to_owned())
}

fn utm_value(text: &str) -> String {
    text.chars()
        .map(|character| match character {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' | '.' => character,
            _ => '-',
        })
        .collect()
}

/// Calls `change` with each `href="…"` value, unescaped, and writes back what it returns.
fn map_links(html: &str, mut change: impl FnMut(&str) -> laravel::Result<Option<String>>) -> laravel::Result<String> {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find("href=\"") {
        let value_start = start + "href=\"".len();
        let Some(length) = rest[value_start..].find('"') else {
            break;
        };
        out.push_str(&rest[..value_start]);
        let value = &rest[value_start..value_start + length];
        let url = value.replace("&amp;", "&");
        match change(&url)? {
            Some(new) => out.push_str(&new.replace('&', "&amp;").replace('"', "%22")),
            None => out.push_str(value),
        }
        rest = &rest[value_start + length..];
    }
    out.push_str(rest);
    Ok(out)
}

/// The open image.
pub async fn open(Params(token): Params<String>) -> laravel::Result<Response> {
    if let Some(mark) = Mark::read(&token).filter(|mark| mark.url.is_empty()) {
        record(&mark, "open").await?;
    }

    Ok(PIXEL.with_headers([("content-type", "image/gif"), ("cache-control", "no-store, max-age=0")]))
}

/// A click: counted, then on to the link the token was signed with.
pub async fn click(Params(token): Params<String>) -> laravel::Result<Redirect> {
    let mark = Mark::read(&token)
        .filter(|mark| !mark.url.is_empty())
        .ok_or_else(|| laravel::abort(404))?;
    record(&mark, "click").await?;

    Ok(Redirect::to(mark.url))
}

/// Counts it, unless the site has turned tracking off since; keeps who only while it tracks per
/// person and the send is still in the log.
async fn record(mark: &Mark, kind: &str) -> laravel::Result<()> {
    if !sites::is_current(mark.site_id) {
        return Ok(());
    }
    let tracking = Tracking::of_site().await?;
    if tracking == Tracking::Off {
        return Ok(());
    }

    let url_hash = hex::encode(Sha256::digest(mark.url.as_bytes()));
    let existing = || {
        LinkCount::on_site()
            .filter(LinkCount::reference.eq(mark.reference.as_str()))
            .filter(LinkCount::kind.eq(kind))
            .filter(LinkCount::url_hash.eq(url_hash.as_str()))
            .first()
    };
    match existing().await? {
        Some(mut count) => update!(count { count += 1 }).await?,
        None => {
            let created = create!(LinkCount {
                reference: mark.reference.as_str(),
                kind: kind,
                url: mark.url.as_str(),
                url_hash: url_hash.as_str(),
                count: 1,
            })
            .await;
            // Another request counted the first one at the same moment.
            if created.is_err()
                && let Some(mut count) = existing().await?
            {
                update!(count { count += 1 }).await?;
            }
        }
    }

    if tracking == Tracking::Person
        && mark.send_id != 0
        && Send::on_site().filter(Send::id.eq(mark.send_id)).count().await? > 0
    {
        create!(Event {
            send_id: mark.send_id,
            kind: kind,
            url: (!mark.url.is_empty()).then(|| mark.url.clone()),
        })
        .await?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utm_tags_go_on_the_sites_own_links() {
        let html = r##"<a href="https://example.com/news?a=1&amp;b=2#top">x</a><a href="https://other.com/">y</a><a href="https://example.com/u">u</a>"##;
        let tagged = with_utm(
            html,
            "https://example.com",
            "newsletter",
            "June news!",
            &["https://example.com/u"],
        );
        assert!(tagged.contains(
            r#"href="https://example.com/news?a=1&amp;b=2&amp;utm_source=newsletter&amp;utm_medium=email&amp;utm_campaign=June-news-#top""#
        ));
        assert!(tagged.contains(r#"href="https://other.com/""#));
        assert!(tagged.contains(r#"href="https://example.com/u""#));
    }
}
