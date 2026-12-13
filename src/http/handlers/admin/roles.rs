use std::collections::BTreeSet;

use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;

use crate::http::precognition::Form;
use crate::models::role::{SUPER_ROLE, encode};
use crate::models::{Permission, Role, RolePolicy, User};
use crate::support::audit::Entry;
use crate::support::i18n;
use ts_rs::TS;

#[laravel::input]
#[validate(authorize(RolePolicy::manage))]
pub struct NewRole {
    #[validate(required, max_length(64))]
    name: String,
    #[transform(lowercase)]
    #[validate(bail, required, max_length(32), regex(r"\A[a-z][a-z0-9_]*\z").message("Use lowercase letters, numbers and underscores."), unique(Role::key))]
    key: String,
    #[validate(max_length(255))]
    description: Option<String>,
    #[serde(default)]
    #[validate(max_items(32))]
    permissions: Vec<String>,
}

#[laravel::input]
#[validate(authorize(RolePolicy::edit, route("role")))]
pub struct EditRole {
    #[validate(required, max_length(64))]
    name: String,
    #[transform(lowercase)]
    #[validate(bail, required, max_length(32), regex(r"\A[a-z][a-z0-9_]*\z").message("Use lowercase letters, numbers and underscores."), unique(Role::key, ignore = route("role")))]
    key: String,
    #[validate(max_length(255))]
    description: Option<String>,
    #[serde(default)]
    #[validate(max_items(32))]
    permissions: Vec<String>,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct PermissionOption {
    key: &'static str,
    label: String,
    /// The name of the module that adds it, for people; `None` for the core's.
    module: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[derive(TS)]
#[ts(export)]
struct RoleRow {
    #[serde(flatten)]
    role: Role,
    permission_keys: Vec<&'static str>,
    users_count: u64,
    can_edit: bool,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(RolePolicy::manage, ()).await?;

    let mut roles = Vec::new();
    for role in Role::query().order_by(Role::id).get().await? {
        let users_count = User::query().filter(User::role.eq(&role.key)).count().await?;
        let permission_keys = role
            .permission_set()
            .iter()
            .map(|permission| permission.key())
            .collect();

        let can_edit = user.can(RolePolicy::edit, &role).await?;

        roles.push(RoleRow {
            role,
            permission_keys,
            users_count,
            can_edit,
        });
    }

    Ok(inertia::render(
        "admin/roles/Index",
        props! { roles, "permissions" => options() },
    ))
}

pub async fn create(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(RolePolicy::manage, ()).await?;

    Ok(inertia::render(
        "admin/roles/Form",
        props! { "role" => None::<Role>, "rolePermissions" => Vec::<&str>::new(), "permissions" => options() },
    ))
}

pub async fn store(Authenticated(user): Authenticated<User>, Form(input): Form<NewRole>) -> laravel::Result<Redirect> {
    let permissions = grantable(&user, &input.permissions).await?;

    let role = create!(Role {
        name: &input.name,
        key: &input.key,
        description: input.description.clone(),
        permissions: encode(&permissions),
    })
    .await?;

    Entry::new("role.created", format!("Created role {}", role.name))
        .by(user.id)
        .on("role", role.id)
        .with(json!({ "permissions": input.permissions }))
        .record()
        .await;

    inertia::flash("toast", "Role created.")?;

    Ok(redirect!(index))
}

pub async fn edit(user: Authenticated<User>, role: Role) -> laravel::Result<Page> {
    user.authorize(RolePolicy::edit, &role).await?;

    let role_permissions: Vec<&str> = role
        .permission_set()
        .iter()
        .map(|permission| permission.key())
        .collect();

    Ok(inertia::render(
        "admin/roles/Form",
        props! { role, "rolePermissions" => role_permissions, "permissions" => options() },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut role: Role,
    Form(input): Form<EditRole>,
) -> laravel::Result<Redirect> {
    if role.is_system && input.key != role.key {
        invalid!(key => "Built-in roles keep their key.");
    }

    if role.key == SUPER_ROLE {
        invalid!(permissions => "The admin role always has every permission.");
    }

    let permissions = grantable(&user, &input.permissions).await?;
    let old_key = role.key.clone();

    // Users hold a role by its key, everywhere and on each site, so a renamed role takes its users
    // with it...
    let permissions = role.encode_keeping_unknown(&permissions);
    db::transaction(async |_| {
        update!(role {
            name: &input.name,
            key: &input.key,
            description: input.description.clone(),
            permissions: &permissions,
        })
        .await?;

        if old_key != input.key {
            for table in ["users", "site_roles"] {
                db::table(table)
                    .filter(db::col("role").eq(&old_key))
                    .update(db::values! { role: &input.key })
                    .await?;
            }
        }

        Ok(())
    })
    .await?;

    Entry::new("role.updated", format!("Updated role {}", role.name))
        .by(user.id)
        .on("role", role.id)
        .with(json!({ "permissions": input.permissions }))
        .record()
        .await;

    inertia::flash("toast", "Role saved.")?;

    Ok(redirect!(edit, &role))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, role: Role) -> laravel::Result<Redirect> {
    user.authorize(RolePolicy::delete, &role).await?;

    let (id, name) = (role.id, role.name.clone());
    role.delete().await?;

    Entry::new("role.deleted", format!("Deleted role {name}"))
        .by(user.id)
        .on("role", id)
        .record()
        .await;

    inertia::flash("toast", "Role deleted.")?;

    Ok(redirect!(index))
}

fn options() -> Vec<PermissionOption> {
    Permission::all()
        .into_iter()
        .map(|permission| PermissionOption {
            key: permission.key(),
            label: match crate::support::content_model::permission_template(permission.key()) {
                Some((template, plural)) => i18n::translate_with(&i18n::current(), template, &[("type", plural)]),
                None => i18n::trans(permission.label()),
            },
            module: match permission {
                Permission::Module(key) => crate::modules::permission(key)
                    .copied()
                    .or_else(|| crate::modules::permission_now(key))
                    .map(|declared| crate::modules::title(declared.module))
                    .or_else(|| {
                        crate::support::content_model::permission_template(key).map(|_| i18n::trans("Content types"))
                    }),
                _ => None,
            },
        })
        .collect()
}

/// The requested permissions, refusing any the acting user doesn't hold themselves.
async fn grantable(user: &User, keys: &[String]) -> laravel::Result<BTreeSet<Permission>> {
    let permissions = parse(keys)?;

    if !user.holds_all(&permissions).await? {
        invalid!(permissions => "You can't give a role permissions you don't have.");
    }

    Ok(permissions)
}

fn parse(keys: &[String]) -> laravel::Result<BTreeSet<Permission>> {
    let mut permissions = BTreeSet::new();

    for key in keys {
        let Some(permission) = Permission::from_key(key) else {
            invalid!(permissions => format!("Unknown permission “{key}”."));
        };
        permissions.insert(permission);
    }

    Ok(permissions)
}
