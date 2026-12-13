//! Short codes for pages: `/q/{code}` sends a visitor to the page's address as it is now, so a
//! printed code keeps working after the page is renamed or moved. Each code is its own campaign in
//! analytics.

use laravel::model::{create, model};
use laravel::time::Timestamp;
use serde::Serialize;
use ts_rs::TS;

use cms_kernel::support::i18n;
use cms_module_pages::models::{LocalizedPage, Page, PageTranslation};

/// The characters of a code: lowercase letters and digits that can't be mistaken for each other
/// when someone types a code from paper.
const ALPHABET: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
const LENGTH: usize = 7;

/// A page's short code, on one site.
#[model(table = "qr_codes", hooks)]
#[derive(TS)]
#[ts(export, rename = "QrCode")]
pub struct QrCode {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub code: String,
    pub page_id: u64,
    /// The language to send visitors to; empty for the content's own.
    #[default]
    pub locale: String,
    /// The analytics campaign; empty means `qr-{code}`.
    #[default]
    pub campaign: String,
    pub created_by: Option<u64>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(QrCode);

impl QrCode {
    /// A new code for `page`, unique across every site, since `/q/{code}` doesn't name one.
    pub async fn make(page: &Page, locale: &str, campaign: &str, by: u64) -> laravel::Result<Self> {
        loop {
            let code = random()?;
            if QrCode::query()
                .filter(QrCode::code.eq(code.as_str()))
                .first()
                .await?
                .is_none()
            {
                return create!(QrCode {
                    code: code.as_str(),
                    page_id: page.id,
                    locale,
                    campaign,
                    created_by: Some(by),
                })
                .await;
            }
        }
    }

    pub fn campaign_name(&self) -> String {
        match self.campaign.is_empty() {
            true => format!("qr-{}", self.code),
            false => self.campaign.clone(),
        }
    }

    /// The short address, as printed.
    pub fn short_url(&self) -> String {
        format!("{}/q/{}", base(), self.code)
    }

    /// Where the code sends visitors now: the page's address in the code's language, with the
    /// campaign tags analytics counts.
    pub async fn target(&self, page: Page) -> laravel::Result<String> {
        let locale = match i18n::locales().is_supported(&self.locale) {
            true => self.locale.clone(),
            false => i18n::locales().content_default(),
        };
        let translations = PageTranslation::of(&page).await?;
        let page = LocalizedPage::best(page, &translations, &locale);

        Ok(format!(
            "{}{}?utm_source=qr&utm_medium=print&utm_campaign={}",
            base(),
            page.url,
            encode(&self.campaign_name())
        ))
    }
}

fn random() -> laravel::Result<String> {
    let mut bytes = [0u8; LENGTH];
    getrandom::fill(&mut bytes).map_err(|error| laravel::Error::msg(error.to_string()))?;

    Ok(bytes
        .iter()
        .map(|byte| ALPHABET[usize::from(*byte) % ALPHABET.len()] as char)
        .collect())
}

pub(crate) fn base() -> String {
    cms_kernel::support::seo::site_base().trim_end_matches('/').to_owned()
}

/// Percent-encodes a query value.
pub(crate) fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// A code as staff see it in the editor panel and the list.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "QrCodeRow")]
pub struct Row {
    pub id: u64,
    pub code: String,
    pub short_url: String,
    pub page_id: u64,
    pub page_title: String,
    /// The page's type, for its editor's address; empty when the page is gone.
    pub content_type: String,
    pub locale: String,
    pub campaign: String,
    #[ts(type = "string")]
    pub created_at: Timestamp,
}

impl Row {
    pub fn new(code: &QrCode, page: Option<&Page>) -> Self {
        Self {
            id: code.id,
            code: code.code.clone(),
            short_url: code.short_url(),
            page_id: code.page_id,
            page_title: page.map(|page| page.title.clone()).unwrap_or_default(),
            content_type: page.map(|page| page.content_type.clone()).unwrap_or_default(),
            locale: code.locale.clone(),
            campaign: code.campaign_name(),
            created_at: code.created_at,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_use_only_unmistakable_characters() {
        let code = random().unwrap();
        assert_eq!(code.len(), LENGTH);
        assert!(code.bytes().all(|c| ALPHABET.contains(&c)), "{code}");
        assert!(!code.contains(['0', 'o', '1', 'l', 'i']), "{code}");
    }

    #[test]
    fn campaign_names_are_encoded() {
        assert_eq!(encode("spring flyer/2027"), "spring%20flyer%2F2027");
    }
}
