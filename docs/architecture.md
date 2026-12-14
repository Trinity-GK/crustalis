# Architecture

## One image, several services

`APP_ROLE` decides what a process serves:

| Role | Serves | Frontend bundle |
| --- | --- | --- |
| `site` | Public pages, sign-up, customer accounts, `/api` | `resources/js/site` (Tailwind + a UI kit, shadcn-vue by default), server-rendered |
| `admin` | `/admin` (the admin module's panel, or a custom admin), staff sign-in and account settings; refuses to start without an admin | `modules/admin/resources/js/admin` (Nuxt UI), browser-rendered |
| `all` | Everything (tests only) | both |

Routes a role doesn't serve are never registered, so they return 404 whatever the user's permissions. Each role sends its own content security policy. The same binary also runs `migrate --force`, `queue:work`, `schedule:work` and `reverb:start`.

In Docker Compose: `site`, `admin`, `worker`, `scheduler`, `ssr` (Node, renders site pages), `reverb`, `redis`, `db` and a one-off `migrate`.

## Project layout

| Path | Contents |
| --- | --- |
| `src/app.rs` | Application setup: migrations, auth, routing, views, middleware, startup checks |
| `src/routes/` | `web.rs` (the kernel's pages), `api.rs` (token API), `channels.rs` (who may listen to which WebSocket channel) |
| `src/http/handlers/` | Request handlers by resource; `admin/` for the site's own staff pages (`make:page -- admin/…`), since the panel is the `admin` module |
| `src/modules/`, `modules/` | The module system and the modules it compiles in, listed in `cms.modules.json` ([modules](modules.md)). Since 2.0 the big features are modules too: `admin` (the panel), `accounts` (sign-up, account pages, user and role screens), `pages` and `media` ([the plan](plans/everything-a-module.md)) |
| `src/http/middleware/` | Permissions, staff 2FA, sudo mode, security headers, shared Inertia props |
| `src/http/precognition.rs` | Live form validation (`Form<T>` and the `precognitive` middleware) |
| `src/models/` | Models with their factories and policies |
| `src/support/` | Domain helpers: audit log, backups, content cache, i18n, Markdown, images, realtime, deployment checks |
| `src/events/`, `src/listeners/` | Auth and content events; audit log and cache listeners |
| `src/config/` | Typed config sections (`Cms`, database pool, schedule, CORS) |
| `src/console/` | Commands (`user:create-admin`, `cms:prune`, `backup:run`) and the schedule; modules add their own (`pages:prune`, `pages:publish-scheduled`) |
| `database/migrations/`, `database/seeders/` | Schema and seed data |
| `resources/js/site`, `modules/admin/resources/js/admin` | The two frontends: the site's, and the admin panel's shell (the admin module's). `resources/js/admin/` holds only the site's own staff pages and sidebar entries |
| `resources/js/shared` | Code both use: i18n, realtime, theme, transitions, generated types and routes |
| `resources/lang/<locale>/` | `site.json`, `admin.json`, `server.json` |
| `resources/views/` | Root HTML for each bundle |
| `tests/` | The kernel's feature tests, one file per area; each module's are in `modules/<name>/tests/` |
| `scripts/` | Code generators and checks |

## A request

1. Global middleware: trusted proxies, security headers (nonce'd CSP, immutable caching for assets and media), request info.
2. Web group: session, CSRF, account checks (suspended users are signed out), locale, server-message translation, Inertia.
3. Route middleware: `Authenticate`, `require_permission(...)`, `require_staff_two_factor`, `require_password` (sudo), throttles, `precognitive`.
4. The handler returns an Inertia page (props typed in Rust), a redirect with a flash toast, or JSON.
5. Site pages are rendered to HTML by the SSR server first; if it's down, the browser renders them.

## Shared props

Every page receives `SharedProps` ([handle_inertia_requests.rs](../src/http/middleware/handle_inertia_requests.rs)): locale and messages, site settings, the user and what they `can` do, links between services, `realtime` (WebSocket address or `null`) and `modules` (each installed module's props under its name). Don't name a page prop the same as a shared one: the page prop wins and shadows it.
