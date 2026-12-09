use laravel::db::{self, AnyTransaction, values};

#[derive(db::FromRow)]
struct Setting {
    key: String,
    value: String,
}

/// Several sites from one installation (docs/multi-site.md). Everything that exists today moves
/// into the default site, id 1, which answers on every host no other site claims.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("sites", |table| {
            table.id();
            table.string("key").length(64).unique();
            table.string("name").length(255);
            // A JSON list of host names, like ["shop.example.com"].
            table.text("hosts");
            table.timestamps();
        })
        .await?;

    let now = laravel::now().timestamp();
    db::table("sites")
        .insert([values! { id: 1, key: "default", name: "Default site", hosts: "[]", created_at: now, updated_at: now }])
        .await?;

    for content in ["pages", "menu_items"] {
        tx.schema()
            .alter(content, |table| {
                table.big_integer("site_id").default(1);
                table.index(["site_id"]);
            })
            .await?;
    }

    // Settings were keyed by name alone; now by site and name.
    let settings: Vec<Setting> = db::table("settings").get().await?;
    tx.schema().drop("settings").await?;
    tx.schema()
        .create("settings", |table| {
            table.id();
            table.big_integer("site_id").default(1);
            table.string("key").length(64);
            table.text("value");
            table.timestamp("updated_at").nullable();
            table.unique(["site_id", "key"]);
        })
        .await?;

    if !settings.is_empty() {
        db::table("settings")
            .insert(
                settings
                    .into_iter()
                    .map(|setting| values! { site_id: 1, key: setting.key, value: setting.value, updated_at: now })
                    .collect::<Vec<_>>(),
            )
            .await?;
    }

    Ok(())
}
