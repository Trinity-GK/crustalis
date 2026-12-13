//! Staff's QR codes: made from a page's editor panel, downloaded for print, and listed under
//! Admin → Content → QR codes for staff with `qr_codes.manage`. Anyone who may edit a page may
//! make, download and remove its codes.

use std::collections::HashMap;

use laravel::http::Response;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::i18n;
use cms_module_pages::models::{Page, PagePolicy};

use crate::codes::{QrCode, Row};
use crate::{MANAGE, drawing};

/// A page's codes, newest first, for its editor panel.
pub async fn of_page(page: &Page) -> laravel::Result<Vec<Row>> {
    Ok(QrCode::on_site()
        .filter(QrCode::page_id.eq(page.id))
        .order_by(QrCode::id.desc())
        .get()
        .await?
        .iter()
        .map(|code| Row::new(code, Some(page)))
        .collect())
}

/// `/admin/qr-codes`: every code on the site.
pub async fn index() -> laravel::Result<InertiaPage> {
    let codes = QrCode::on_site().order_by(QrCode::id.desc()).limit(500).get().await?;
    let ids: Vec<u64> = codes.iter().map(|code| code.page_id).collect();
    let pages: HashMap<u64, Page> = Page::on_site()
        .filter(Page::id.is_in(ids))
        .get()
        .await?
        .into_iter()
        .map(|page| (page.id, page))
        .collect();
    let rows: Vec<Row> = codes
        .iter()
        .map(|code| Row::new(code, pages.get(&code.page_id)))
        .collect();

    Ok(inertia::render("admin/qr_codes/Index", props! { "codes" => rows }))
}

#[laravel::input]
#[validate(authenticated)]
pub struct CodeInput {
    #[validate(required)]
    page_id: u64,
    #[validate(max_length(10))]
    locale: Option<String>,
    #[validate(max_length(100))]
    campaign: Option<String>,
}

/// Makes a code for a page the person may edit.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<CodeInput>,
) -> laravel::Result<Redirect> {
    let page = editable(&user, input.page_id).await?;
    let locale = input.locale.unwrap_or_default();
    if !locale.is_empty() && !i18n::locales().is_supported(&locale) {
        invalid!(locale => "Choose one of the site’s languages.");
    }
    let campaign = campaign(input.campaign.as_deref().unwrap_or_default());
    if campaign.is_none() {
        invalid!(campaign => "Use letters, numbers, spaces, - and _ only.");
    }

    let code = QrCode::make(&page, &locale, campaign.as_deref().unwrap_or_default(), user.id).await?;
    Entry::new(
        "qr_code.created",
        format!("Made QR code {} for “{}”", code.code, page.title),
    )
    .by(user.id)
    .on("qr_code", code.id)
    .record()
    .await;

    inertia::flash("toast", "QR code made.")?;
    Ok(Redirect::back())
}

#[laravel::query]
pub struct Format {
    format: Option<String>,
}

/// `/admin/qr-codes/{code}/image?format=svg|png`: the code to download for print.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Query(format): Query<Format>,
) -> laravel::Result<Response> {
    let code = found(id).await?;
    editable(&user, code.page_id).await?;
    let text = code.short_url();
    let name = format!("qr-{}", code.code);

    let (body, kind, extension) = match format.format.as_deref() {
        Some("png") => (drawing::png(&text, 1200), "image/png", "png"),
        _ => (drawing::svg(&text).map(String::into_bytes), "image/svg+xml", "svg"),
    };
    let Some(body) = body else {
        laravel::abort!(404);
    };

    Ok(body
        .into_response()
        .with_header("content-type", kind)
        .with_header(
            "content-disposition",
            format!("attachment; filename=\"{name}.{extension}\""),
        )
        .with_header("cache-control", "no-store"))
}

/// Removes a code; a printed copy of it then leads nowhere.
pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    let code = found(id).await?;
    if !user.can_do(MANAGE).await? {
        editable(&user, code.page_id).await?;
    }
    let (id, name) = (code.id, code.code.clone());
    code.delete().await?;
    Entry::new("qr_code.deleted", format!("Removed QR code {name}"))
        .by(user.id)
        .on("qr_code", id)
        .record()
        .await;

    inertia::flash("toast", "QR code removed.")?;
    Ok(Redirect::back())
}

async fn found(id: u64) -> laravel::Result<QrCode> {
    match QrCode::on_site().filter(QrCode::id.eq(id)).first().await? {
        Some(code) => Ok(code),
        None => laravel::abort!(404),
    }
}

async fn editable(user: &User, page_id: u64) -> laravel::Result<Page> {
    let Some(page) = Page::on_site().filter(Page::id.eq(page_id)).first().await? else {
        laravel::abort!(404);
    };
    laravel::abort_unless(user.can(PagePolicy::update, &page).await?, 403)?;

    Ok(page)
}

/// A campaign name analytics can show: trimmed, letters, digits, spaces, `-` and `_`.
fn campaign(written: &str) -> Option<String> {
    let written = written.trim();
    written
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .then(|| written.to_owned())
}

#[cfg(test)]
mod tests {
    use super::campaign;

    #[test]
    fn campaign_names_are_plain_words() {
        assert_eq!(campaign("  Spring flyer_2027 ").as_deref(), Some("Spring flyer_2027"));
        assert_eq!(campaign("").as_deref(), Some(""));
        assert_eq!(campaign("a&b"), None);
    }
}
