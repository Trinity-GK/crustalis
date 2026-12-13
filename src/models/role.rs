use std::collections::BTreeSet;
use std::sync::Arc;

use laravel::auth::{Access, policy};
use laravel::model::model;
use laravel::time::Timestamp;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::models::User;
use ts_rs::TS;

/// Something a role may do. Stored as its dotted name, like `pages.publish`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Permission {
    AdminAccess,
    PagesView,
    PagesCreate,
    PagesEdit,
    PagesPublish,
    PagesDelete,
    PostsView,
    PostsCreate,
    PostsEdit,
    PostsPublish,
    PostsDelete,
    MediaManage,
    UsersManage,
    UsersImpersonate,
    RolesManage,
    SettingsManage,
    AuditView,
    SystemManage,
    /// Defining content types in the admin (Admin → Content model).
    ContentModelManage,
    /// Editing the values of the site's globals (Admin → Globals).
    GlobalsEdit,
    /// A permission an installed module adds, by its key, such as `Permission::Module("reviews.manage")`.
    /// The module lists it in `Module::permissions`; a key no module lists is held by no one but admins.
    Module(&'static str),
}

impl Permission {
    /// Editing the menus, now the menus module's permission (same key, so roles keep it).
    #[deprecated(since = "1.4.0", note = "use `cms_module_menus::MANAGE`")]
    #[allow(non_upper_case_globals)]
    pub const MenusManage: Self = Self::Module("menus.manage");

    /// The core's own permissions; [`all`](Self::all) adds the installed modules'.
    pub const CORE: [Self; 20] = [
        Self::AdminAccess,
        Self::PagesView,
        Self::PagesCreate,
        Self::PagesEdit,
        Self::PagesPublish,
        Self::PagesDelete,
        Self::PostsView,
        Self::PostsCreate,
        Self::PostsEdit,
        Self::PostsPublish,
        Self::PostsDelete,
        Self::MediaManage,
        Self::UsersManage,
        Self::UsersImpersonate,
        Self::RolesManage,
        Self::SettingsManage,
        Self::AuditView,
        Self::SystemManage,
        Self::ContentModelManage,
        Self::GlobalsEdit,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::AdminAccess => "admin.access",
            Self::PagesView => "pages.view",
            Self::PagesCreate => "pages.create",
            Self::PagesEdit => "pages.edit",
            Self::PagesPublish => "pages.publish",
            Self::PagesDelete => "pages.delete",
            Self::PostsView => "posts.view",
            Self::PostsCreate => "posts.create",
            Self::PostsEdit => "posts.edit",
            Self::PostsPublish => "posts.publish",
            Self::PostsDelete => "posts.delete",
            Self::MediaManage => "media.manage",
            Self::UsersManage => "users.manage",
            Self::UsersImpersonate => "users.impersonate",
            Self::RolesManage => "roles.manage",
            Self::SettingsManage => "settings.manage",
            Self::AuditView => "audit.view",
            Self::SystemManage => "system.manage",
            Self::ContentModelManage => "content_model.manage",
            Self::GlobalsEdit => "globals.edit",
            Self::Module(key) => key,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::AdminAccess => "Open the admin panel",
            Self::PagesView => "View all pages, including drafts",
            Self::PagesCreate => "Create pages",
            Self::PagesEdit => "Edit pages",
            Self::PagesPublish => "Publish and unpublish pages",
            Self::PagesDelete => "Delete and restore pages",
            Self::PostsView => "View all posts, including drafts",
            Self::PostsCreate => "Create posts",
            Self::PostsEdit => "Edit posts",
            Self::PostsPublish => "Publish and unpublish posts",
            Self::PostsDelete => "Delete and restore posts",
            Self::MediaManage => "Upload and manage media",
            Self::UsersManage => "Manage users",
            Self::UsersImpersonate => "View the site as another user",
            Self::RolesManage => "Manage roles and permissions",
            Self::SettingsManage => "Change site settings",
            Self::AuditView => "View the audit log",
            Self::SystemManage => "Jobs, backups and system health",
            Self::ContentModelManage => "Define content types and globals",
            Self::GlobalsEdit => "Edit globals",
            Self::Module(key) => crate::modules::permission(key)
                .map(|declared| declared.label)
                .or_else(|| crate::modules::permission_now(key).map(|declared| declared.label))
                .or_else(|| crate::support::content_model::permission_label(key))
                .unwrap_or(key),
        }
    }

    /// Every permission a role can hold: the core's, each installed module's, then those of the
    /// types the current site defines in the admin.
    pub fn all() -> Vec<Self> {
        Self::CORE
            .into_iter()
            .chain(crate::modules::permissions().iter().map(|declared| declared.permission))
            .chain(crate::support::content_model::site_permissions())
            .chain(
                crate::modules::permissions_now()
                    .into_iter()
                    .map(|declared| declared.permission),
            )
            .collect()
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::CORE
            .into_iter()
            .find(|permission| permission.key() == key)
            .or_else(|| crate::modules::permission(key).map(|declared| declared.permission))
            .or_else(|| crate::support::content_model::permission(key))
            .or_else(|| crate::modules::permission_now(key).map(|declared| declared.permission))
    }
}

impl Serialize for Permission {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.key())
    }
}

impl<'de> Deserialize<'de> for Permission {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let key = String::deserialize(deserializer)?;
        Self::from_key(&key).ok_or_else(|| serde::de::Error::custom(format!("unknown permission `{key}`")))
    }
}

/// The role key that holds every permission, now and in the future.
pub const SUPER_ROLE: &str = "admin";

#[model]
#[derive(TS)]
#[ts(export)]
pub struct Role {
    pub id: u64,
    pub key: String,
    pub name: String,
    pub description: Option<String>,
    /// A JSON array of permission keys; `["*"]` means every permission.
    pub permissions: String,
    #[default]
    pub is_system: bool,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

impl Role {
    pub fn permission_set(&self) -> BTreeSet<Permission> {
        decode(&self.permissions)
    }

    /// `permissions`, encoded to replace this role's, plus the keys it holds that this install
    /// doesn't know: those of a module that's removed for now (or not added back yet after an
    /// upgrade). Saving a role mustn't lose them, or adding the module back grants nothing.
    pub fn encode_keeping_unknown(&self, permissions: &BTreeSet<Permission>) -> String {
        let stored: Vec<String> = serde_json::from_str(&self.permissions).unwrap_or_default();
        let mut keys: Vec<String> = permissions
            .iter()
            .map(|permission| permission.key().to_owned())
            .collect();
        for key in stored {
            if key != "*" && Permission::from_key(&key).is_none() && !keys.contains(&key) {
                keys.push(key);
            }
        }
        serde_json::to_string(&keys).unwrap_or_else(|_| "[]".to_owned())
    }
}

/// The permissions a role key grants, cached for the rest of the request.
#[laravel::once]
pub async fn permissions_for(role_key: String) -> laravel::Result<Arc<BTreeSet<Permission>>> {
    let role = Role::first_where(Role::key.eq(&role_key)).await?;

    Ok(Arc::new(role.map(|role| role.permission_set()).unwrap_or_default()))
}

/// A role key's display name, cached for the rest of the request.
#[laravel::once]
pub async fn name_of(role_key: String) -> laravel::Result<Option<String>> {
    Ok(Role::first_where(Role::key.eq(&role_key)).await?.map(|role| role.name))
}

pub fn encode(permissions: &BTreeSet<Permission>) -> String {
    serde_json::to_string(
        &permissions
            .iter()
            .map(|permission| permission.key())
            .collect::<Vec<_>>(),
    )
    .unwrap_or_else(|_| "[]".to_owned())
}

fn decode(permissions: &str) -> BTreeSet<Permission> {
    let keys: Vec<String> = serde_json::from_str(permissions).unwrap_or_default();

    if keys.iter().any(|key| key == "*") {
        return Permission::all().into_iter().collect();
    }

    keys.iter().filter_map(|key| Permission::from_key(key)).collect()
}

pub struct RolePolicy;

#[policy]
impl RolePolicy {
    pub async fn manage(user: &User) -> laravel::Result<bool> {
        user.can_do(Permission::RolesManage).await
    }

    /// Changing a role changes what everyone holding it can do, on every site, so a non-admin needs
    /// `roles.manage` on every site and may only edit roles they fully outrank: not built-in roles
    /// (every sign-up holds `user`), not one of their own roles, and not a role with permissions
    /// they lack anywhere.
    pub async fn edit(user: &User, role: &Role) -> laravel::Result<Access> {
        if !user.can_do_everywhere(Permission::RolesManage).await? {
            return Ok(Access::deny("This action is unauthorized."));
        }

        if user.is_admin() {
            return Ok(Access::allow());
        }

        if role.is_system
            || user.roles_anywhere().await?.contains(&role.key)
            || !user.holds_all(&role.permission_set()).await?
        {
            return Ok(Access::deny(
                "You can only change roles with fewer permissions than yours.",
            ));
        }

        Ok(Access::allow())
    }

    pub async fn delete(user: &User, role: &Role) -> laravel::Result<Access> {
        if !user.can_do_everywhere(Permission::RolesManage).await? {
            return Ok(Access::deny("This action is unauthorized."));
        }

        if role.is_system {
            return Ok(Access::deny("Built-in roles can't be deleted."));
        }

        if !user.is_admin()
            && (user.roles_anywhere().await?.contains(&role.key) || !user.holds_all(&role.permission_set()).await?)
        {
            return Ok(Access::deny(
                "You can only change roles with fewer permissions than yours.",
            ));
        }

        let held_on_a_site = crate::models::SiteRole::query()
            .filter(crate::models::SiteRole::role.eq(&role.key))
            .exists()
            .await?;
        if held_on_a_site || User::query().filter(User::role.eq(&role.key)).exists().await? {
            return Ok(Access::deny(
                "Move this role's users to another role before deleting it.",
            ));
        }

        Ok(Access::allow())
    }
}
