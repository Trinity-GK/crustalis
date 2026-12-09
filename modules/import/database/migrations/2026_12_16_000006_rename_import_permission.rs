use laravel::db::{self, AnyTransaction, values};

#[derive(db::FromRow)]
struct Role {
    id: i64,
    permissions: String,
}

/// The core's `content.import` permission is the import module's `import.content` now (module
/// permissions start with the module's name). Roles that granted it keep the grant.
pub async fn migrate(_tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let roles: Vec<Role> = db::table("roles").select(["id", "permissions"]).get().await?;

    for role in roles {
        if role.permissions.contains("\"content.import\"") {
            let permissions = role.permissions.replace("\"content.import\"", "\"import.content\"");
            db::table("roles")
                .filter(db::col("id").eq(role.id))
                .update(values! { permissions: permissions })
                .await?;
        }
    }

    Ok(())
}
