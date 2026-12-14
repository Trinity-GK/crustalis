# Plan: 2.0, everything is a module

Status: steps 1 to 4 (passkeys, seo, content checks, page hooks) done. Step 5 is in two parts: 5a (the page handlers, routes, admin screens, site pages and their tests in `modules/pages`) is done; 5b is several PRs, because the models can only leave once nothing in the kernel uses them: the content AI tools (done), then the page shared props (done), the kernel's hooks for what it asked pages directly (the overview, media usage, the data export, scheduled work, the presence channel; done), then the support code and listeners (done; `tags` and `content_types` stay with the models), then hooks so the kernel stops using the page models (boot, permissions, the AI overview, the seeders; done), then the models, `content_types`, Markdown and blocks, `PageWentLive` and `cms_kernel::pages` (done; the content cache stays in the kernel, since settings, menus and media also refresh it). The page permissions (keys unchanged), the per-site route parameters and the page tables' migrations are the pages module's now, so step 5 is done; the menu and consent tables' migrations moved to their modules with them. Step 6 is done: the media library is the `media` module (models, handlers, `/img`, image processing, the AI tools, its migrations and screens), `media.manage` kept its key, and what modules add to it is its `MediaHooks` (the places that use files, image services). Step 7 is under way: the kernel seams are in (impersonation state, `User::disable_two_factor`, ordered account settings entries), and the `accounts` module has the user and role screens, two-factor resets, site roles, starting an impersonation, signing up, the password reset, and the person's profile, password, sessions and data pages, so step 7 is done. Pages say whether the account pages are installed (`accountPages`), and the kernel's layouts link to them only then. Step 8 is done: the panel (its screens, routes and Nuxt UI bundle) is the `admin` module, every module's admin screens and admin code build and register only with it, and the admin service refuses to start without it. Step 9 is done: `minimal` is the kernel alone and `headless` is pages, media and the API without the admin; CI builds every preset and runs the tests of both presets without the admin, where tests of admin screens are left out (`#[cfg(module = "admin")]`). Step 10 is in: `cms:update` adds the modules a site had as kernel features, and docs/upgrading.md has the 1.x → 2.0 steps and import map; the release follows. 1.10.0 is released; the `1.x` branch holds 1.x after it, steps 2 and 3 included. The roadmap entry is [2.0: everything is a module](../roadmap.md#20-everything-is-a-module); the background is [Kernel and modules](../module-plan.md#kernel-and-modules-everything-optional).

## Goal

The kernel is the framework layer and nothing else. Every feature, pages and the admin shell included, is a module, so:

- A new feature is a module that depends on the modules it builds on, not a change spread through the kernel.
- A headless, API-only or members-only site installs only what it needs, and the kernel alone builds, boots and passes its tests.
- A 1.x site upgrades in place and keeps its data, role grants and settings.

## Where things stand

Twenty-nine features are modules already. What's left in the kernel (`src/`, about 27,000 lines):

| Area | What | Who builds on it |
| --- | --- | --- |
| Pages | `Page`, revisions, locks, translations, proposed changes, page redirects, tags, content types and entries, the content model, globals, trash, Markdown and blocks, editing, reviewing and translating, the content cache, public page rendering (home, pages, posts, tags) | 24 of the 29 modules, and the `Module` trait itself (`LocalizedPage`, `Content`, `page_fields`, `content_types`, `blocks`, `serves_home`) |
| Media | `Media`, folders, sizes and framing, responsive images, image variants, the library screens | `og_images`, `import`, `image_providers`, the editor |
| Accounts | sign-in, registration, password reset, email verification, two-factor, passkeys, sessions, profile, the data export, impersonation, the user and role screens | every admin screen (`User` is the signed-in person) and the `Module` trait (`dashboard(&User)`) |
| Admin shell | the Nuxt UI layout, navigation, overview, settings and system screens | every module with admin screens |
| Provisional | SEO fields, the sitemap and structured data, passkeys, the core's content checks | listed in [module-api.md](../module-api.md#provisional); nothing depends on them |

The hard part is that the `Module` trait names pages and users. Moving pages out means the page hooks leave the trait.

## Decisions

1. **The kernel keeps identity and scoping.** `User`, `Role`, permissions, `Site`, settings, the audit log, notices, mail, i18n, the head helpers (`seo::describe`, renamed `support::head`), health, backups, updates and the system screen stay. The framework's session auth needs one user model (`auth.session::<Users<User>>()`), and every module checks permissions and records audit entries, so identity is the contract all modules share, as `Site` already is. What moves is what people *do* with accounts: the flows and screens.
2. **Modules depend on modules through Cargo, not only the manifest.** `cms-module-comments` depends on `cms-module-pages` in its `Cargo.toml` and in `module.json` `requires`, and imports `cms_module_pages::models::Page`. This is the 2.0 breaking change for module authors, and the upgrade guide gives the import map.
3. **A module's hooks for others live in that module.** The page hooks (`page_fields`, `content_types`, `blocks`, `block_types`, `content_checks`, `serves_home`, `share_image`) move from the kernel's `Module` trait to a `PageHooks` trait in `pages`, which other modules implement and register when they install. The kernel's trait keeps only what any module can use without pages.
4. **Migrations keep their file names and permissions keep their keys**, as in every extraction so far, so a site that ran them doesn't run them again and its role grants stay.
5. **Main stays releasable.** The steps that don't break the module API (1 to 3) can ship in 1.x minor releases, from the `1.x` branch, which starts where main was before step 4. Main keeps the 1.x version number until 2.0.0 is released, rather than a `2.0.0-dev` one: the build checks each module's `cms` range against it and ignores pre-release tags, so `2.0.0-dev` would refuse every module until all ranges change at the release.

## Steps

Each step is one pull request that leaves main green, the kernel-alone build included.

### In 1.x (no breaking changes)

1. **Passkeys** become the `passkeys` module, next to `magic_links` and `social_login`: the model, the four handlers, the support code, the account pages and the sign-in button (through `ModuleLoginOptions`), installed by default.
2. **Sitemap, robots.txt and structured data** become the `seo` module. The page SEO fields stay with pages, so they move in step 5. The head helpers stay in the kernel.
3. **The core's content checks** become the `content_checks` module, through the existing `content_checks` hook. The checks for links to the site's own pages look up pages, so they stay with pages and move in step 5.

Then release 1.10 (or the next minor release) from main.

### In 2.0 (breaking, on main as `2.0.0-dev`)

4. **Split the `Module` trait.** Add `PageHooks` and the registration for module-to-module hooks, and move the page hooks there, while pages are still in the kernel. Modules switch over in the same PR. This is the API break, done once, before anything moves.
5. **Pages** become the `pages` module (`cms-module-pages`), with posts, tags, content types and entries, the content model, globals, trash, revisions, locks, translations, proposed changes, page redirects, the editor, the page SEO fields and the content cache. The 24 modules that use pages depend on it. Public rendering (home, pages, tags) moves with it; a site without pages shows a module's home or the framework's default.
6. **Media** becomes the `media` module. Pages require media (cover images, the editor's uploads).
7. **Account flows** become the `accounts` module: registration, password reset, the password, profile, sessions and devices, deleting the account, the data export, starting an impersonation, and the user and role screens. The kernel keeps `User`, `Role` and what every way of signing in needs, so a site without the module still signs people in with a password, `magic_links`, `social_login` or `passkeys`:
   - signing in and out at `/login`, which the framework sends guests to and which shows the modules' sign-in buttons, and the two-factor challenge, which `magic_links` and `social_login` hand over to;
   - email verification, which the framework requires a route for while `User` must verify its email;
   - confirming the password, which kernel screens and six modules ask for;
   - setting up two-factor, since staff must have it (`REQUIRE_STAFF_2FA`) and are sent there; the admin's reset of someone else's moves;
   - whether a session is an impersonation and ending it, which the shared props, the language switch and signing out read.

   The module can't be switched off: the framework finds its pages (the password reset form) in every installed crate and refuses to start if their routes are missing. It lands in three pull requests: the kernel seams (impersonation state, `User::disable_two_factor`, ordered account settings entries, and kernel tests that used the user screens only as an example), then the user and role screens, then the person's own account pages and the public flows.
8. **The admin shell** becomes the `admin` module: the Nuxt UI layout, navigation, overview, settings and system screens, and the admin bundle's entry. Without it the admin service doesn't start, as the module plan says.
9. **Presets and CI**: the `minimal` preset is the kernel alone; `headless` is `pages`, `media` and `api` without the admin; CI builds and tests each preset.
10. **The upgrade guide and data migrations**: the import map for module authors, settings that moved, `cms.modules.json` gaining the new modules for every existing site, then release 2.0.0.

## Risks

- **Steps 5 to 8 are large.** Pages alone is roughly half the kernel. Each is split into smaller PRs where it can be (models first, then admin screens, then public rendering), as long as main stays green between them.
- **Cargo build times** grow with more crates; sccache and the existing workspace split keep it in check.
- **Module order**: hooks run in install order, and `requires` decides it. A module that implements `PageHooks` must install after `pages`.
