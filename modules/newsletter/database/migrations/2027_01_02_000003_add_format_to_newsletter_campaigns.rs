use laravel::db::AnyTransaction;

/// A campaign is written in Markdown into its template (`markdown`) or as a whole MJML document
/// (`mjml`).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("newsletter_campaigns", |table| {
            table.string("format").length(10).default("markdown");
        })
        .await
}
