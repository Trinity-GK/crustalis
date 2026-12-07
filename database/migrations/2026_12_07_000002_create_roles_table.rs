use laravel::db::{self, AnyTransaction, values};

/// Roles become rows with editable permission lists. The three built-in roles keep the keys that
/// `users.role` already stores, so no user changes role.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("roles", |table| {
            table.id();
            table.string("key").length(32).unique();
            table.string("name").length(64);
            table.string("description").length(255).nullable();
            table.text("permissions");
            table.boolean("is_system").default(false);
            table.timestamps();
        })
        .await?;

    let now = laravel::now().timestamp();

    db::table("roles")
        .insert([
            values! {
                key: "user",
                name: "User",
                description: "Customers and visitors with an account.",
                permissions: "[]",
                is_system: true,
                created_at: now,
                updated_at: now,
            },
            values! {
                key: "editor",
                name: "Editor",
                description: "Writes, publishes and manages content and media.",
                permissions: r#"["admin.access","pages.view","pages.create","pages.edit","pages.publish","pages.delete","media.manage"]"#,
                is_system: true,
                created_at: now,
                updated_at: now,
            },
            values! {
                key: "admin",
                name: "Admin",
                description: "Everything, including users, roles and settings.",
                permissions: r#"["*"]"#,
                is_system: true,
                created_at: now,
                updated_at: now,
            },
        ])
        .await?;

    Ok(())
}
