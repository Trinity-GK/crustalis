use laravel::db::{self, AnyTransaction, values};

#[derive(db::FromRow)]
struct Role {
    id: i64,
    permissions: String,
}

/// The core's `messages.read` permission is the contact module's `contact.read` now (module
/// permissions start with the module's name). Roles that granted it keep the grant.
pub async fn migrate(_tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let roles: Vec<Role> = db::table("roles").select(["id", "permissions"]).get().await?;

    for role in roles {
        if role.permissions.contains("\"messages.read\"") {
            let permissions = role.permissions.replace("\"messages.read\"", "\"contact.read\"");
            db::table("roles")
                .filter(db::col("id").eq(role.id))
                .update(values! { permissions: permissions })
                .await?;
        }
    }

    Ok(())
}
