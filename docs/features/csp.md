# Content security policy

Every response outside debug mode carries a strict `Content-Security-Policy`. Scripts run only with a fresh nonce, the public site allows no inline styles, and other origins are let in only from configuration, never hard-coded. This limits what an injected script or a compromised third party could do.

## In the admin

There is nothing to switch on. Staff change the policy indirectly:

- **Admin → Scripts** adds a third-party script and, under **Also sends data to**, the origins it reports to ([Third-party scripts](third-party-scripts.md)).
- With the [CSP reports](csp-reports.md) module, browsers report what the policy blocked, listed under **Admin → CSP reports**.

## Settings

The policy grows from these settings. Each origin is added only where it's needed:

| Setting | Adds |
| --- | --- |
| `MEDIA_URL` | Its origin to `img-src` |
| `ASSET_URL` | Its origin to `img-src`, `font-src` and `style-src` |
| `IMAGE_PROVIDER` (`imgproxy`, `cloudflare`, `imgix`, `bunny`) | The provider's origin to `img-src` ([Responsive images](responsive-images.md)) |
| `BROADCAST_CONNECTION`, `REVERB_*` | The WebSocket origin to `connect-src` ([Live updates](live-updates.md)) |
| `SENTRY_DSN` with `SENTRY_FRONTEND_SAMPLE_RATE` above `0` | The DSN's origin to `connect-src` |
| `TURNSTILE_SITE_KEY` | `https://challenges.cloudflare.com` to `frame-src`, on the site only |
| Active third-party scripts | Their origins to `img-src` and `connect-src`, on the site only |
| `APP_DEBUG` | `true` sends no policy at all, because Vite's dev server injects styles and a WebSocket |

On the site the policy looks like this (origins vary):

```text
default-src 'self'; script-src 'nonce-…' 'strict-dynamic'; style-src 'self' 'nonce-…';
img-src 'self' data: https://cdn.example.com; font-src 'self'; connect-src 'self' wss://ws.example.com;
worker-src 'self'; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none';
report-uri https://example.com/csp-reports; report-to csp
```

The admin allows `style-src 'self' 'unsafe-inline'`, because Nuxt UI writes its colour variables in a runtime `<style>` tag.

## For developers

**Scripts and styles.** Script tags in the views carry the request's nonce, `<script nonce="{{ csp_nonce() }}">` ([resources/views/site.html](../../resources/views/site.html)), and `'strict-dynamic'` trusts what they load. Don't add inline `style` attributes to site templates: they're blocked outside debug mode. Set a style from script after mount instead, as `<Image>` does for the focal point.

**A module that needs an origin** declares it with the `csp()` hook, per bundle. Only `https://host`, `https://host:port` and `https://*.domain.tld` are accepted; anything else is dropped with a warning:

```rust
use cms_kernel::modules::{Csp, Module};
use cms_kernel::support::i18n::Bundle;

impl Module for Maps {
    fn csp(&self, bundle: Bundle) -> Csp {
        match bundle {
            Bundle::Site => Csp {
                img: vec!["https://tiles.example.com".to_owned()],
                connect: vec!["https://api.example.com".to_owned()],
                ..Csp::default()
            },
            Bundle::Admin => Csp::default(),
        }
    }
}
```

The fields are `img`, `connect`, `font` and `frame`. Scripts need no entry. The origins are added only while the module is switched on.

**Core changes.** A new origin the core needs goes into `security_headers` in [src/http/middleware/mod.rs](../../src/http/middleware/mod.rs), read from configuration.

**Reports.** A module names the path browsers report to with `csp_reports()`; the core then adds `report-uri`, `report-to csp` and a `Reporting-Endpoints` header. Without such a module, the policy asks for no reports.

**Testing.** Run the app with `APP_DEBUG=false` to see the policy ([tests/kernel/services.rs](../../tests/kernel/services.rs)):

```rust
fn site_service_in_production_mode() -> Application {
    app::testing::configure()
        .with_envs([("APP_ROLE", "site"), ("APP_DEBUG", "false")])
        .create()
}

#[laravel::test(app = site_service_in_production_mode)]
async fn the_site_allows_no_inline_styles(app: Application) {
    app.get("/login")
        .await
        .assert_header_contains("content-security-policy", "style-src 'self' 'nonce-")
        .assert_header_contains("content-security-policy", "script-src 'nonce-");
}
```

## Limits and gotchas

- In development (`APP_DEBUG=true`) there is no policy, so a violation shows up only in production or a test with debug off. The browser tests (`npm run test:e2e`) run with the strict policy and fail on any console error.
- A CDN or proxy that adds its own policy must allow the same origins, or the stricter one wins.
- Other headers sent with it: `X-Frame-Options: DENY`, `Referrer-Policy`, `Permissions-Policy`, `Cross-Origin-Opener-Policy`, and HSTS when `APP_URL` is `https://`.

## See also

- [Users and security](../users-and-security.md#http-hardening), the SVC-3, DEP-2, MOD-2 and CSP rules in [Business rules](../business-rules.md#content-security-policy-reports)
- [Configuration](../configuration.md), [Modules](../modules.md#the-rust-half)
