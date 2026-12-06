# Rust CMS

Laravel for Rust + Inertia + Vue 3. The admin panel uses **Nuxt UI**; the public site and auth pages use plain **Tailwind**. SQLite by default.

## Getting started

```sh
cargo run -- migrate
cargo run -- db:seed                 # sample "Welcome" page only, no users
cargo run -- user:create-admin       # prompts for name, email and password
npm run dev                          # app + queue worker + Vite at http://127.0.0.1:8000
```

Roles: `user` (dashboard and own profile), `editor` (manages pages), `admin` (pages and users). Set `REGISTRATION_ENABLED=false` in `.env` to turn off public sign-up.

## Security defaults

- Bcrypt passwords; 12+ characters with mixed case and a number; login throttled per email+IP, plus route throttles on register/reset.
- Session regenerated on login; changing a password signs out other devices; suspended users are signed out on their next request.
- CSRF protection, encrypted session (`SESSION_ENCRYPT=true`) and HttpOnly cookies; set `APP_URL` to `https://…` in production so cookies get `Secure` and HSTS is sent.
- Every admin action is authorized on the server (role middleware + policies). Fill structs block mass assignment, so `role` can't be submitted on sign-up.
- CSP with per-request script nonces outside debug mode, plus `X-Frame-Options: DENY`, `Referrer-Policy`, `Permissions-Policy` and COOP. Nuxt UI icons are bundled at build time, so nothing is fetched from third parties.
- Page bodies render as escaped text. If you add Markdown or HTML, sanitize it before using `v-html`.

## Production checklist

`APP_ENV=production`, `APP_DEBUG=false`, an HTTPS `APP_URL`, `npm run build` then `cargo run --release`, a running queue worker (password reset mail is queued), a real `MAIL_MAILER`, `middleware.trust_proxies([...])` if you're behind a load balancer, and database backups.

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
