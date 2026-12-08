use laravel::db::{self, AnyTransaction, col, values};

/// Pages become one content type among several (see `docs/content-types.md`). Roles that could
/// already do something with pages get the same rights over posts, so nobody loses the blog.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("pages", |table| {
            table.string("content_type").length(40).default("page").index();
            // The type's own fields as a JSON object, checked against its schema on every save.
            table.text("fields").nullable();
        })
        .await?;

    let roles: Vec<(i64, String)> = db::table("roles").select(["id", "permissions"]).get().await?;

    for (id, permissions) in roles {
        let mut keys: Vec<String> = serde_json::from_str(&permissions).unwrap_or_default();
        let granted: Vec<String> = keys
            .iter()
            .filter_map(|key| key.strip_prefix("pages."))
            .map(|action| format!("posts.{action}"))
            .filter(|key| !keys.contains(key))
            .collect();

        if granted.is_empty() {
            continue;
        }

        keys.extend(granted);
        db::table("roles")
            .filter(col("id").eq(id))
            .update(values! { permissions: serde_json::to_string(&keys)? })
            .await?;
    }

    Ok(())
}
