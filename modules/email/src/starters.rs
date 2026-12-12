//! The templates each site starts with, in the look chosen under Settings (Plain, Newsletter or
//! Announcement). They use the site's email style throughout, so most sites never edit the MJML.

use laravel::model::create;

use crate::models::{Kind, Template, Version};
use cms_kernel::support::i18n;

/// `(key, name, kind)` of the starter templates.
pub const STARTERS: &[(&str, &str, Kind)] = &[
    ("message", "Message", Kind::Transactional),
    ("newsletter", "Newsletter", Kind::Marketing),
];

pub const LOOKS: &[(&str, &str)] = &[
    ("plain", "Plain"),
    ("newsletter", "Newsletter"),
    ("announcement", "Announcement"),
];

/// Seeds the starter templates in the site's chosen look, the first time it has none.
pub async fn ensure_for_site() -> laravel::Result<()> {
    let look = cms_kernel::modules::settings::of("email".to_owned())
        .await?
        .text("look")
        .to_owned();
    ensure(&look).await
}

/// Seeds the starter templates on the current site the first time it has none.
pub async fn ensure(look: &str) -> laravel::Result<()> {
    if Template::on_site().count().await? > 0 {
        return Ok(());
    }
    let locale = i18n::locales().content_default();
    for (key, name, kind) in STARTERS {
        let template = create!(Template {
            key: *key,
            name: *name,
            kind: kind.as_str(),
        })
        .await?;
        create!(Version {
            template_id: template.id,
            locale: locale.as_str(),
            subject: subject(key),
            preheader: "",
            mjml: mjml(look, key),
            note: "Starter template",
            created_by: None::<u64>,
        })
        .await?;
    }
    Ok(())
}

pub fn subject(key: &str) -> &'static str {
    match key {
        "newsletter" => "News from {{ style.site }}",
        _ => "{{ heading }}",
    }
}

/// The starter MJML for `key` in `look`.
pub fn mjml(look: &str, key: &str) -> String {
    let content = match key {
        "newsletter" => NEWSLETTER_CONTENT,
        _ => MESSAGE_CONTENT,
    };
    let footer = match key {
        "newsletter" => MARKETING_FOOTER,
        _ => FOOTER,
    };
    page(look, content, footer)
}

/// An account email's MJML in `look` (`account_mail`), with a button and the link when it has one.
pub fn account_mjml(look: &str, with_link: bool) -> String {
    let content = match with_link {
        true => ACCOUNT_LINK_CONTENT,
        false => ACCOUNT_NOTICE_CONTENT,
    };
    page(look, content, FOOTER)
}

fn page(look: &str, content: &str, footer: &str) -> String {
    let header = match look {
        "newsletter" => NEWSLETTER_HEADER,
        "announcement" => ANNOUNCEMENT_HEADER,
        _ => PLAIN_HEADER,
    };
    format!(
        "<mjml>\n{HEAD}\n  <mj-body background-color=\"{{{{ style.background }}}}\" width=\"{{{{ style.width }}}}\">\n{header}\n{content}\n{footer}\n  </mj-body>\n</mjml>\n"
    )
}

const HEAD: &str = r#"  <mj-head>
    <mj-attributes>
      <mj-all font-family="{{ style.font }}" />
      <mj-text color="{{ style.text }}" font-size="16px" line-height="1.6" />
      <mj-button background-color="{{ style.button }}" color="{{ style.button_text }}" border-radius="{{ style.radius }}" font-size="16px" />
    </mj-attributes>
    <mj-style>a { color: {{ style.link }}; }</mj-style>
  </mj-head>"#;

const PLAIN_HEADER: &str = r#"    <mj-section padding="24px 0 8px">
      <mj-column>
        <mj-text font-size="20px" font-weight="bold">{{ style.site }}</mj-text>
      </mj-column>
    </mj-section>"#;

const NEWSLETTER_HEADER: &str = r#"    <mj-section background-color="{{ style.button }}" padding="20px 0">
      <mj-column>
        <mj-text color="{{ style.button_text }}" font-size="22px" font-weight="bold" align="center">{{ style.site }}</mj-text>
      </mj-column>
    </mj-section>"#;

const ANNOUNCEMENT_HEADER: &str = r#"    <mj-section padding="40px 0 8px">
      <mj-column>
        <mj-text font-size="14px" letter-spacing="2px" align="center">{{ style.site }}</mj-text>
        <mj-divider border-color="{{ style.button }}" border-width="3px" width="64px" />
      </mj-column>
    </mj-section>"#;

const MESSAGE_CONTENT: &str = r#"    <mj-section background-color="{{ style.body }}" padding="32px 24px">
      <mj-column>
        <mj-text font-size="24px" font-weight="bold">{{ heading }}</mj-text>
        <mj-text>{{ text }}</mj-text>
        <mj-button href="{{ url }}">{{ button }}</mj-button>
      </mj-column>
    </mj-section>"#;

const NEWSLETTER_CONTENT: &str = r#"    <mj-section background-color="{{ style.body }}" padding="32px 24px">
      <mj-column>
        <mj-text>{{ content }}</mj-text>
      </mj-column>
    </mj-section>"#;

const ACCOUNT_LINK_CONTENT: &str = r#"    <mj-section background-color="{{ style.body }}" padding="32px 24px">
      <mj-column>
        <mj-text font-size="24px" font-weight="bold">{{ heading }}</mj-text>
        <mj-text>{{ intro }}</mj-text>
        <mj-button href="{{ url }}">{{ button }}</mj-button>
        <mj-text>{{ expiry }}</mj-text>
        <mj-text font-size="13px">{{ fallback }}<br /><a href="{{ url }}">{{ url }}</a></mj-text>
      </mj-column>
    </mj-section>"#;

const ACCOUNT_NOTICE_CONTENT: &str = r#"    <mj-section background-color="{{ style.body }}" padding="32px 24px">
      <mj-column>
        <mj-text font-size="24px" font-weight="bold">{{ heading }}</mj-text>
        <mj-text>{{ intro }}</mj-text>
        <mj-text>{{ advice }}</mj-text>
      </mj-column>
    </mj-section>"#;

const FOOTER: &str = r#"    <mj-section padding="16px 24px">
      <mj-column>
        <mj-text font-size="12px" align="center">{{ style.footer }}</mj-text>
      </mj-column>
    </mj-section>"#;

const MARKETING_FOOTER: &str = r#"    <mj-section padding="16px 24px">
      <mj-column>
        <mj-text font-size="12px" align="center">{{ style.footer }}<br />{{ style.address }}</mj-text>
        <mj-text font-size="12px" align="center"><a href="{{ unsubscribe_url }}">{{ unsubscribe_label }}</a></mj-text>
      </mj-column>
    </mj-section>"#;

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::mjml;

    #[test]
    fn email_every_starter_compiles_in_every_look() {
        for (look, _) in LOOKS {
            for (key, _, _) in STARTERS {
                let source = mjml::apply_style(&mjml(look, key), &BTreeMap::from([("width", "600px".to_owned())]));
                let html = mjml::compile(&source).unwrap_or_else(|problem| panic!("{look}/{key}: {problem:?}"));
                assert!(!html.contains("style."), "{look}/{key} left a style placeholder");
            }
            for with_link in [true, false] {
                let source = mjml::apply_style(
                    &account_mjml(look, with_link),
                    &BTreeMap::from([("width", "600px".to_owned())]),
                );
                mjml::compile(&source).unwrap_or_else(|problem| panic!("{look}/account: {problem:?}"));
            }
        }
    }
}
