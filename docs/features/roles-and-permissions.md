# Roles and permissions

A role is a named list of permissions, and every user has one role. The server checks a permission on every request; the admin only hides what you may not use. Admins edit roles under **Admin → Roles**.

## In the admin

The built-in roles are `user` (no permissions), `editor` (pages, posts and media) and `admin` (every permission, always). The list marks them **Built-in**, names each role's permissions, and shows how many users hold each role; the number opens those users.

**Add a role**, for example a writer whose edits to live pages need approval:

1. Open **Admin → Roles** and press **New role**.
2. Fill in **Name**, **Key** (lowercase letters, numbers and underscores) and an optional **Description**.
3. Tick the **Permissions**: here `admin.access`, `pages.view`, `pages.create` and `pages.edit`, but not `pages.publish`. Module permissions are grouped under the module's name.
4. Press **Create role** and confirm your password if asked ([Sudo mode](sudo-mode.md)).

Give the role to people under **Admin → Users** → **Edit** → **Role**.

**Change or delete a role** with **Edit** or the delete action on its row. Built-in roles keep their key and can't be deleted, the admin role's permissions can't be changed, and a role still held by users can't be deleted: its delete button is greyed out and says how many to move first.

| Permission | Allows |
| --- | --- |
| `admin.access` | Open the admin panel |
| `pages.view`, `.create`, `.edit`, `.publish`, `.delete` | Page work; without `publish`, edits to live pages wait for approval (pages module) |
| `posts.view`, `.create`, `.edit`, `.publish`, `.delete` | The same for posts (pages module) |
| `content_model.manage` | Define content types and globals in **Admin → Content model** (pages module) |
| `globals.edit` | Fill in the site's globals in **Admin → Globals** (pages module) |
| `content.{key}.view` … `.delete` | The same five for each type defined in the admin, listed under **Content types** (pages module) |
| `media.manage` | Upload, move and delete media (media module) |
| `users.manage`, `users.impersonate`, `roles.manage` | Users, signing in as a customer, roles |
| `settings.manage` | Site settings, scripts and webhooks |
| `audit.view`, `system.manage` | The audit log; failed jobs, backups and Admin → Modules |

Installed modules add their own, such as `menus.manage`, `comments.moderate`, `forms.manage` or `redirects.manage`. The full list is in [Users and security](../users-and-security.md#roles-and-permissions).

## Settings

Roles live in the database, so there are no environment settings. `REQUIRE_STAFF_2FA` (default `true`) decides whether people with `admin.access` must set up two-factor authentication first.

## For developers

Guard routes with `require_permission`. The admin's own groups do it like this ([src/routes/web.rs](../../src/routes/web.rs)):

```rust
use crate::http::middleware::require_permission;
use crate::models::Permission;

route
    .middleware(require_permission(Permission::UsersManage))
    .group(|route| {
        route.get("/users", admin::users::index);
    });
```

Inside a handler, ask the user:

```rust
laravel::abort_unless(user.can_do(Permission::AuditView).await?, 403)?;

let can_approve = user.can_do(cms_module_pages::permissions::PAGES_PUBLISH).await?;
```

`can_do` is always true for admins. For a single record, use the model's policy, as handlers do with `user.authorize(PagePolicy::update, &page).await?`.

A module declares its own permissions, keyed `<module>.<what>`, and lists them so the roles editor shows them:

```rust
use cms_kernel::models::Permission;

pub const MODERATE: Permission = Permission::Module("comments.moderate");

impl Module for Comments {
    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(MODERATE, "Moderate comments")]
    }
}
```

Translate the label in the module's `lang/<locale>/server.json`. A key not named for the module is dropped with a warning. A module that took permissions over from the core keeps their keys and lists their other prefixes in `permission_prefixes()`, as the pages module does for `posts`, `content_model` and `globals`; a prefix that's another installed module's name is ignored.

The page, post, content model and globals permissions are the pages module's constants (`cms_module_pages::permissions::PAGES_VIEW` and so on). Before 2.0 they were `Permission` variants; those names still work but are deprecated.

In Vue, hide what the user can't use with the shared `auth` prop. `auth.permissions` holds the keys; `auth.can` has shortcuts for the kernel's screens, such as `manageUsers` and `manageSettings`:

```ts
import { usePage } from '@inertiajs/vue3';

const may = (permission: string) => usePage().props.auth.permissions.includes(permission);
```

In tests, `staff_with` makes a staff user with 2FA in a new role granting exactly the permissions named:

```rust
let moderator = app::testing::staff_with(&["admin.access", "comments.moderate"]).await?;
```

## Limits and gotchas

- You can't give a role permissions you don't hold yourself, and you can't remove your own admin role.
- Roles store permission keys. Removing a module leaves its keys in roles; they grant nothing until the module is back.
- On a [multi-site](multi-site.md) installation a user's role applies to every site unless an admin sets another one for a site (Admin → Users → a person → **Roles on each site**). Permission checks use the role on the site being worked on. The admin role can't be given per site.
- Hiding a button is never the check. Every route and handler must check again.

## See also

- [Users and security](../users-and-security.md#roles-and-permissions) and the ROLE rules in [Business rules](../business-rules.md#roles-and-permissions)
- [Modules: permissions](../modules.md#permissions)
- [src/models/role.rs](../../src/models/role.rs), [modules/accounts/src/admin/roles.rs](../../modules/accounts/src/admin/roles.rs) (the accounts module), [src/http/middleware/mod.rs](../../src/http/middleware/mod.rs)
