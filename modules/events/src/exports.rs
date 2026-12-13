//! Sign-ups as a download, as Admin → Events lists them.

use laravel::prelude::*;

use crate::admin::{SignUpFilters, filtered};
use crate::events::EVENT;
use crate::models::{EventSignup, WAITING};
use cms_kernel::modules::exports::Table;
use cms_module_pages::models::Page;

pub async fn table(request: &Request) -> laravel::Result<Table> {
    let filters: SignUpFilters = request.query().await?;
    let signups = filtered(&filters)
        .order_by(EventSignup::starts_at.asc())
        .order_by(EventSignup::id.asc())
        .get()
        .await?;
    let events = Page::on_site().filter(Page::content_type.eq(EVENT.key)).get().await?;

    let mut table = Table::new(&["Event", "Date", "Name", "Email", "Status", "Language", "Signed up"]);
    for signup in signups {
        let event = events
            .iter()
            .find(|event| event.id == signup.page_id)
            .map(|event| event.title.clone());
        let status = if signup.status == WAITING {
            "Waiting list"
        } else {
            "Has a place"
        };
        table.push(vec![
            event.into(),
            signup.starts_at.into(),
            signup.name.into(),
            signup.email.into(),
            cms_kernel::support::i18n::trans(status).into(),
            signup.locale.into(),
            signup.created_at.into(),
        ]);
    }

    Ok(table)
}
