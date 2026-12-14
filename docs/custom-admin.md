# Your own admin

The admin under `/admin`, the `admin` module, is one way to work with the CMS. A site can replace it
entirely, with screens in any frontend or none, and still use every module. Accounts, the public site,
the API and the AI tools stay as they are. Without the module and without a replacement there is no
admin: the admin service (`APP_ROLE=admin`) refuses to start, and a site that serves both answers
`404` under `/admin`.

## Replacing it

Call `cms_kernel::admin::replace` before the application is configured, in `app/lib.rs`:

```rust
pub fn configure() -> ApplicationBuilder {
    modules::install(modules::Registry { modules: INSTALLED, manifests: MANIFESTS, pages: PAGES });
    cms_kernel::admin::replace(my_admin::routes);
    cms_kernel::configure().with_migrations(migrations())
}
```

```rust
// my_admin.rs
pub fn routes(route: &mut Router) {
    route.get("/", dashboard::show);          // /admin
    route.get("/pages", pages::index);        // /admin/pages
    route.put("/pages/{page}", pages::update);
}
```

Your routes are mounted at `/admin` behind the same guards as the built-in admin:

- the person is signed in and holds `admin.access`;
- their email address is verified;
- staff have two-factor authentication.

Sign-in and account pages, including 2FA and sessions, are still the kernel's (passkeys are the passkeys module's). After signing
in, staff land on `/admin`.

## What changes

- **Gone:** every screen the built-in admin has under `/admin`: the kernel's (pages, media, users,
  roles, settings, content model…) and each module's (redirects, menus, forms…). They're not
  registered at all, so they answer `404`. `AppRole::serves_admin()` is false, and that's how modules
  know to leave their screens out. `AppRole::answers_admin()` still says whether this process answers
  `/admin`.
- **Kept:** the public site and every module's site routes, the API module, the AI tools (the mcp
  module), permissions and roles, module settings and page fields, content types and globals,
  scheduled jobs, events and webhooks.

The admin role is still a separate service (`APP_ROLE=admin`). Your admin runs there, and the public
container still has no admin routes.

## Reaching the CMS from your admin

Build on the same code the built-in screens and the AI tools use. It applies the permissions,
checks, approvals and audit entries.

| To | Use |
| --- | --- |
| Do anything an AI assistant can, across the core and every switched-on module | `tools::offered(&user, &config, can_write)` lists the tools this person may use, with JSON schemas; `tools::call(&user, &config, can_write, name, args)` runs one |
| Create, edit, trash and restore content of any type | `cms_module_pages::support::editing::{create, update, trash, untrash, restore_revision}` (the pages module; require it) |
| Translations and approvals | `cms_module_pages::support::translating::{save, remove}`, `cms_module_pages::support::reviewing::{approve, drop}` |
| Content types and their fields | `support::content_types::{all, find}`, `ContentType::check`; defining them `support::content_model::define` |
| Globals | `cms_module_pages::support::globals::{values, save, define}` |
| Site settings | `support::settings::{current, save}` |
| Module settings and page fields | `modules::settings::{of, save}`, `pages::fields::{sections, accept, save, of}` |
| Permissions | `Permission::all()` (the core's, modules' and defined types'), `user.can_do(permission)` |
| Which modules are on | `modules::enabled(&config)`, `modules::all_with_settings()` |

The tools are often the shortest way in. Each one is a documented JSON operation that checks
permissions, and the list grows with every module (docs/ai-assistants.md).

A working example, a dashboard and a page list on the kernel's models, is in
[tests/custom_admin.rs](../tests/custom_admin.rs), along with the tests that keep these rules.

## Limits

- Links the CMS sends point to built-in screens, for example in notification emails ("Review the
  change at /admin/pages/12/edit"). Serve those paths in your admin, or redirect them.
- Inertia pages you render under `/admin` use the `admin` root view and bundle while the admin module
  is installed, and the site's once it's removed (`npm run module:remove admin`, which also leaves
  its screens out of the build). Replace those with your own frontend's.
- Modules from elsewhere that register admin screens without checking `role.serves_admin()` keep
  them. All the modules in this repository check it.
