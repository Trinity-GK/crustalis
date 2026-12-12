use laravel::db::{self, AnyTransaction, values};

/// A bounce webhook secret for each mail provider, so backup providers report bounces too. The one
/// secret saved before goes to the main provider, which is the one it was for.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("email_webhook_secrets", |table| {
            table.id();
            table.string("provider").length(20).unique();
            table.text("secret");
            table.timestamps();
        })
        .await?;

    let saved: Vec<(i64, Option<String>)> = db::table("email_bounce_settings")
        .select(["id", "webhook_secret"])
        .get()
        .await?;
    let mut providers: Vec<(i64, i64, String)> = db::table("mail_settings")
        .select(["position", "id", "provider"])
        .get()
        .await?;
    providers.sort();
    if let (Some((_, Some(secret))), Some((_, _, provider))) = (saved.first(), providers.first())
        && !secret.is_empty()
    {
        let now = laravel::now().timestamp();
        db::table("email_webhook_secrets")
            .insert([values! {
                provider: provider.as_str(),
                secret: secret.as_str(),
                created_at: now,
                updated_at: now,
            }])
            .await?;
    }

    tx.schema()
        .alter("email_bounce_settings", |table| {
            table.drop_column("webhook_secret");
        })
        .await
}
