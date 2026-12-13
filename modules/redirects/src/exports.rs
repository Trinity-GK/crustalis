//! The redirects as a download.

use laravel::prelude::*;

use crate::admin::redirects::{ListQuery, filtered};
use crate::models::SiteRedirect;
use cms_kernel::modules::exports::{Cell, Table};

pub async fn table(request: &Request) -> laravel::Result<Table> {
    let query: ListQuery = request.query().await?;
    let redirects = filtered(&query).order_by(SiteRedirect::from_path).get().await?;

    let mut table = Table::new(&["From", "To", "Status", "Note", "Hits", "Last used", "Added"]);
    for redirect in redirects {
        table.push(vec![
            redirect.from_path.into(),
            redirect.to.into(),
            Cell::Integer(redirect.status),
            redirect.note.into(),
            Cell::Integer(redirect.hits),
            redirect.last_hit_at.into(),
            redirect.created_at.into(),
        ]);
    }

    Ok(table)
}
