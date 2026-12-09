use laravel::db::{self, AnyTransaction, values};

#[derive(db::FromRow)]
struct Setting {
    site_id: i64,
    value: String,
}

/// "Count page views" was a core site setting (`analytics`); it's now the module's own
/// (`analytics.count`, under Admin → Settings → Analytics). Each site keeps its choice.
pub async fn migrate(_tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let settings: Vec<Setting> = db::table("settings")
        .select(["site_id", "value"])
        .filter(db::col("key").eq("analytics"))
        .get()
        .await?;

    if !settings.is_empty() {
        let now = laravel::now().timestamp();
        db::table("settings")
            .insert(
                settings
                    .into_iter()
                    .map(|setting| {
                        let value = if setting.value == "0" { "0" } else { "1" };
                        values! { site_id: setting.site_id, key: "analytics.count", value: value, updated_at: now }
                    })
                    .collect::<Vec<_>>(),
            )
            .await?;
    }

    db::table("settings").filter(db::col("key").eq("analytics")).delete().await?;

    Ok(())
}
