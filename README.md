# Rust CMS

Laravel for Rust + Inertia + Vue 3, deployed as **two services from one image**:

| Service | `APP_ROLE` | Serves | Frontend |
| --- | --- | --- | --- |
| Site | `site` | Public pages, sign-up, customer accounts | shadcn-vue + Tailwind + typography (`resources/js/site`) |
| Admin | `admin` | `/admin`, staff sign-in and account settings | Nuxt UI (`resources/js/admin`) |

Both share the models, policies, migrations and business rules in `src/`. Each service registers only its own routes, renders only its own bundle, and sends its own content security policy. The same image also runs `migrate --force` and `queue:work`.

## Getting started (local)

```sh
cargo run -- migrate
cargo run -- db:seed                 # sample "Welcome" page only, no users
cargo run -- user:create-admin       # prompts for name, email and password
npm run dev                          # site, admin, queue worker and Vite
```

- Site: http://127.0.0.1:8000
- Admin: http://localhost:8001

The two use different hostnames so their cookies stay separate, as they would on separate domains. Local development uses SQLite.

## Docker

```sh
cp docker/compose.env.example docker/compose.env    # set APP_KEY and DB_PASSWORD
docker compose --env-file docker/compose.env up --build
docker compose --env-file docker/compose.env run --rm -it admin user:create-admin
```

This runs Postgres, a one-off `migrate` job, and the `site`, `admin` and `worker` containers. The site is at http://localhost:8000 and the admin at http://admin.localhost:8001.

Roles: `user` (dashboard and own profile), `editor` (manages pages), `admin` (pages and users). The full rule set, with the test that proves each rule, is in [docs/business-rules.md](docs/business-rules.md).

| Setting | Default | Effect |
| --- | --- | --- |
| `APP_ROLE` | `site` | `site` or `admin`, which service this process is (tests use `all`) |
| `SITE_URL` / `ADMIN_URL` | – | Base URLs each service uses to link to the other |
| `REGISTRATION_ENABLED` | `true` | `false` turns off public sign-up (admins can still create users) |
| `REQUIRE_STAFF_2FA` | `true` | Editors and admins must confirm 2FA before they can open `/admin` |

Page bodies are Markdown, rendered and sanitized on the server ([src/support/markdown.rs](src/support/markdown.rs)) and styled with Tailwind's `prose` classes. To add shadcn-vue components to the site, run `npm run shadcn -- add <component>`.

## Tests

```sh
cargo test                          # all business-rule tests
cargo test --target-dir target/test # on Windows while `npm run dev` is running (it locks the main .exe)
```

## Two-factor authentication

TOTP (RFC 6238, works with any authenticator app) with 8 single-use recovery codes. Codes are single-use even inside their 30-second window, challenges expire after 5 minutes and lock after 5 wrong codes, and secrets and recovery codes are encrypted at rest with `APP_KEY`. Users manage it at `/settings/two-factor`; an admin can reset another user's 2FA from the user's edit page.

## Validation: one source of truth

Every form's rules live only in its Rust `#[laravel::input]` struct. The admin forms validate live as you leave each field through a port of [Laravel Precognition](https://laravel.com/docs/precognition) in [src/http/precognition.rs](src/http/precognition.rs):

- In the handler, take `Form<T>` instead of `Valid<T>`. It validates and authorizes the same way, and returns `204` before the handler body runs when the request is a Precognition check.
- On the route, add `.middleware(precognitive)`. It marks the response for the client and returns only the errors for the fields being checked.
- In Vue, use `useForm(method, url, data)`, call `form.validate('field')` on blur, and `form.submit()` to save.

Only routes whose handler takes `Form<T>` should get the middleware: a `Valid<T>` handler has no early exit, so a Precognition request would save.

## Security defaults

- Bcrypt passwords; 12+ characters with mixed case and a number; login throttled per email+IP, plus route throttles on register/reset.
- Session regenerated on login; changing a password signs out other devices; suspended users are signed out on their next request.
- CSRF protection, encrypted session (`SESSION_ENCRYPT=true`) and HttpOnly cookies; set `APP_URL` to `https://…` in production so cookies get `Secure` and HSTS is sent.
- Optional TOTP 2FA for everyone, required for staff by default (see above).
- Every admin action is authorized on the server (role middleware + policies). Fill structs block mass assignment, so `role` can't be submitted on sign-up.
- CSP with per-request script nonces outside debug mode, plus `X-Frame-Options: DENY`, `Referrer-Policy`, `Permissions-Policy` and COOP. The site also allows no inline styles; the admin allows them because Nuxt UI needs them. Nuxt UI icons are bundled at build time, so nothing is fetched from third parties.
- The admin service has no public pages and the site service has no admin routes (`404`). Put the admin hostname behind a VPN or IP allowlist if you can.
- Page bodies are Markdown, sanitized on the server with an allowlist (`ammonia`) before they reach `v-html`.

## Production checklist

`APP_ENV=production`, `APP_DEBUG=false`, an HTTPS `APP_URL` per service, separate `SESSION_COOKIE` names, `npm run build` then `cargo run --release` (or the Docker image), a running queue worker (password reset mail is queued), a real `MAIL_MAILER`, `middleware.trust_proxies([...])` if you're behind a load balancer, and database backups.

---

<p align="center"><a href="https://laravel.com" target="_blank"><img src="https://raw.githubusercontent.com/laravel/art/master/logo-lockup/5%20SVG/2%20CMYK/1%20Full%20Color/laravel-logolockup-cmyk-red.svg" width="400" alt="Laravel Logo"></a></p>

## About Laravel

Laravel for Rust is a full-stack web framework built for ambitious applications. We believe building software should be a productive, rewarding experience from day one. Laravel gives you everything you need out of the box by handling the foundational pieces of modern web development, such as:

- [Simple, fast routing engine](https://laravel.com/rust/docs/routing).
- Modern frontends in React or Vue with [Inertia](https://laravel.com/rust/docs/inertia).
- Expressive [request validation](https://laravel.com/rust/docs/validation).
- Multiple back-ends for [session](https://laravel.com/rust/docs/session) and [cache](https://laravel.com/rust/docs/cache) storage.
- Expressive, intuitive [database ORM](https://laravel.com/rust/docs/models).
- Database agnostic [schema migrations](https://laravel.com/rust/docs/migrations).
- [Robust background job processing](https://laravel.com/rust/docs/queues).
- [Concurrent task management](https://laravel.com/rust/docs/tasks).
- [Durable, fault-tolerant workflows](https://laravel.com/rust/docs/workflows).
- [Real-time event broadcasting](https://laravel.com/rust/docs/broadcasting).

Laravel is accessible, powerful, and provides tools required for large, robust applications.

## Learning Laravel

Laravel for Rust has extensive and thorough [documentation](https://laravel.com/rust/docs), making it a breeze to get started with the framework. If you're new to Laravel for Rust, start with the [installation guide](https://laravel.com/rust/docs/installation).

## Code of Conduct

In order to ensure that the Laravel community is welcoming to all, please review and abide by the [Code of Conduct](https://laravel.com/docs/contributions#code-of-conduct).

## Security Vulnerabilities

Please review [our security policy](https://github.com/laravel/rust/security/policy) on how to report security vulnerabilities.

## License

Laravel for Rust is open-sourced software licensed under the [MIT license](https://opensource.org/licenses/MIT).
