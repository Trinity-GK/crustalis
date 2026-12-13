//! `/q/{code}`: where a scanned code lands. It sends the visitor on to the page's address as it is
//! now, tagged as the code's campaign. A temporary redirect, so browsers ask again next time and a
//! page moved since still works.

use laravel::http::Response;
use laravel::prelude::*;

use cms_module_pages::models::Page;

use crate::codes::QrCode;

pub async fn show(Params(code): Params<String>) -> laravel::Result<Response> {
    let code = code.to_ascii_lowercase();
    let Some(code) = QrCode::on_site().filter(QrCode::code.eq(code.as_str())).first().await? else {
        laravel::abort!(404);
    };
    let Some(page) = Page::live().filter(Page::id.eq(code.page_id)).first().await? else {
        laravel::abort!(404);
    };

    Ok(Redirect::to(code.target(page).await?)
        .into_response()
        .with_header("cache-control", "no-store")
        .with_header("x-robots-tag", "noindex"))
}
