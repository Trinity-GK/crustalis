use laravel::db::AnyTransaction;

/// Which MJML compiler the installation uses: the built-in one, or the official MJML API with its
/// application id and secret (encrypted). One row, or none for the built-in one.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("email_compiler_settings", |table| {
            table.id();
            table.string("compiler").length(10).default("builtin");
            table.string("api_app_id").length(100).default("");
            table.text("api_secret").nullable();
            table.timestamps();
        })
        .await
}
