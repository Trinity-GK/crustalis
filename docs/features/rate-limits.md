# Rate limits

The `rate_limits` module lets staff limit how often each visitor may ask for an address on the site: a busy search page, a form that gets spammed, or the whole site during an attack. It comes on top of the limits built into sign-in, forms, the API and the rest, which are listed in [Users and security](../users-and-security.md#rate-limits).

A visitor over a limit gets `429 Too Many Requests` with a `Retry-After` header, and the request isn't handled. A signed-in person is counted on their own; visitors who aren't signed in are counted by IP address (`TRUSTED_PROXIES` decides which address that is behind a proxy).

## In the admin

**Add a limit**

1. Open **Admin → Settings → Rate limits** and press **New rate limit**.
2. **Address**: a path on this site.
   - `/contact`: that address only.
   - `/blog/*`: `/blog` and everything under it.
   - `/*`: the whole site.
3. **Requests**: **All**, **Reading (GET)** (opening pages) or **Sending (POST)** (forms and other changes).
4. **Limit per visitor** and **Per**: how many requests a minute, an hour or a day, from 1 to 100,000.
5. Add a **Note** if it helps, and press **Save rate limit**.

Only the most specific limit applies to a request: one for `/blog/my-post` wins over `/blog/*`, which wins over `/*`; one for sending wins over one for all requests on the same address. Each address can have one limit per kind of request.

**Edit** changes a limit and starts everyone's count for it afresh, so raising a limit lets in at once the visitors it held back. Removing one leaves only the built-in limits. Adding, changing and removing limits is in the audit log.

The admin, the API (`/api`, which has its own limits and runs outside the site's middleware), and what pages need to load and stay connected (`/build`, `/storage`, `/img`, `/icons`, `/broadcasting`, `/up`, `/health`, `/sw.js`, `/favicon.ico`) are never limited here, so a `/*` limit can't lock staff out or break the site's styles and images. Addresses are compared decoded, with repeated slashes as one, so `/%62log` counts as `/blog`.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `RATE_LIMITS_ENABLED` | `true` | Apply the limits and serve their screen. `false` leaves only the built-in limits |

Permission: `rate_limits.manage` ("Manage rate limits"). Remove the module with `npm run module:remove rate_limits`; its table (`rate_limits`) stays.

The counts are kept in the cache store. With more than one server, use a shared store (`CACHE_STORE=redis` or `database`), or each server counts on its own. Each server reads a site's limits again every 10 seconds, and at once after it saves a change.

## For developers

The module adds web middleware ([limits.rs](../../modules/rate_limits/src/limits.rs)) that finds the request's rule and hands it to the framework's `Throttle`, the same middleware the routes' own limits use:

```rust
Throttle::new(rule.limit())
    .bucket(format!("rate-limit:{}:{}/{}", rule.id, rule.max_requests, rule.per))
    .handle(request, next)
    .await
```

To limit a route in code instead, add `Throttle` to it, with a bucket of its own:

```rust
route
    .post("/quotes", quotes::store)
    .middleware(Throttle::per_minute(5).bucket("quotes"));
```

Tests: `modules/rate_limits/tests` (RATE-1 to RATE-7 in [the business rules](../business-rules.md#rate-limits)).
