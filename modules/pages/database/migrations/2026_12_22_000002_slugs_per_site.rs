use laravel::db::AnyTransaction;

/// Slugs are unique per site, not across the installation (docs/multi-site.md), so `/about` can
/// exist on every site. Translations and old addresses take their page's site, which is how they're
/// looked up.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("pages", |table| {
            table.drop_unique(["slug"]);
            table.unique(["site_id", "slug"]);
        })
        .await?;

    for table in ["page_translations", "page_redirects"] {
        tx.schema()
            .alter(table, |table| {
                table.big_integer("site_id").default(1);
            })
            .await?;
    }
    tx.query("UPDATE page_translations SET site_id = (SELECT pages.site_id FROM pages WHERE pages.id = page_translations.page_id)")
        .statement()
        .await?;
    tx.query("UPDATE page_redirects SET site_id = (SELECT pages.site_id FROM pages WHERE pages.id = page_redirects.page_id)")
        .statement()
        .await?;
    for table in ["page_translations", "page_redirects"] {
        tx.schema()
            .alter(table, |table| {
                table.drop_unique(["locale", "slug"]);
                table.unique(["site_id", "locale", "slug"]);
            })
            .await?;
    }

    Ok(())
}
