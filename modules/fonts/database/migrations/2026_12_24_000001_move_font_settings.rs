use laravel::db::{self, AnyTransaction, values};

/// The body and heading fonts were core site settings; they're the module's own now. Each site keeps
/// its choice.
pub async fn migrate(_tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    move_core_settings().await
}

/// `body_font` and `heading_font` (before 1.4) become `fonts.body` and `fonts.heading`, on every site.
pub async fn move_core_settings() -> laravel::Result<()> {
    for (old, new) in [("body_font", "fonts.body"), ("heading_font", "fonts.heading")] {
        db::table("settings")
            .filter(db::col("key").eq(old))
            .update(values! { key: new })
            .await?;
    }

    Ok(())
}
