# API

The `api` module adds a JSON API under `/api/v1`, for scripts and apps that work with a person's profile or the site's pages. Requests authenticate with a personal access token the person makes in their account settings. A token works only on the site it was made on, and its scopes decide what it may do.

The API reads until staff let it write (**Admin → Settings → API**), and even then a token can only ever do what its owner's role allows. The plan for the rest of 2.1, the endpoints that write, is in [docs/plans/api-writes.md](../plans/api-writes.md).

## In the admin

**Settings → API** (`/admin/api`) is for staff with **Manage the API** (`api.manage`). It asks for your password as it opens if you haven't confirmed it in the last three hours ([Sudo mode](sudo-mode.md)). Each change is in the audit log.

- **Let the API write on this site**: off by default. Off stops every write at once and keeps the settings and every token. Turning it on is logged as "Let the API write to pages".
- **What it may write**: the resources that have write scopes, such as `pages` (from the scopes of the modules that are switched on). A token needs the resource's scope as well, such as `pages:write`.
- **Who may make tokens that write**: the roles whose members may give a token write scopes and write with it. Only `admin` until you choose others. Taking a role off stops its tokens writing at once. Everyone else can still make tokens that read.
- **Longest a token that writes lasts (days)**: 90 by default, at most 365. Tokens that only read may last up to a year, or never expire.
- **Most tokens per person**: 10 by default, per site.
- **Tokens that work on this site**: everyone's tokens here, with their owner, scopes (write scopes in amber), last use and expiry, never the token itself. The bin revokes one at once, for a token that leaked or a person who left.

Each site has its own settings ([Multi-site](multi-site.md)).

## On the site

Tokens are made by each person for themselves:

1. Sign in on the site and open **Settings → API tokens** (`/settings/api-tokens`). It's listed while the module is on. Creating a token asks for your password if you haven't confirmed it recently.
2. Under **Create a token**, give it a **Name**, tick its **Permissions** and, optionally, **Expires after (days)** (1–365; empty means **Never**). Only the scopes your role allows here are listed, and the write scopes only once staff let the API write. A token that can write must expire, within the site's limit.
3. Press **Create token**. Copy it from **Copy your new token now**: "For your security it won't be shown again."
4. **Revoke** stops a token at once. The list shows this site's tokens, when each was last used and when it expires.

**API reference** links to `/api/docs`, the reference page built from the OpenAPI document.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `API_ENABLED` | `true` | Serve the API under `/api`, its docs, Settings → API tokens and Admin → Settings → API |

Remove it with `npm run module:remove api`. Its table, `personal_access_tokens`, stays, since migrations only go forward.

## Scopes

A scope is `<resource>:<action>`. The ones the API itself offers:

| Scope | Allows | The owner needs |
| --- | --- | --- |
| `profile:read` | Their name, email address and role | Nothing |
| `pages:read` | Pages and posts that are live | Nothing |
| `pages:write` | Creating pages and posts and changing drafts | `pages.edit` |
| `pages:publish` | Publishing, scheduling and unpublishing | `pages.publish` |
| `pages:delete` | Moving to the trash | `pages.delete` |

The write scopes are offered once staff let the API write to `pages`; their endpoints come later in 2.1. Other modules add theirs (see below). A request may use a scope only while all of these hold, checked on every request:

1. the token holds the scope;
2. the token's owner still holds the scope's permission on this site;
3. for a write, staff let the API write to the scope's resource here, and the owner's role is one that may write.

Tokens made before 2.1 may hold `*`. It still reads everything, and never writes: a write needs its scope named.

## For developers

**Call the API**

```sh
curl -H "Authorization: Bearer cms_…" https://example.com/api/v1/me
curl -H "Authorization: Bearer cms_…" https://example.com/api/v1/pages
curl https://example.com/api/openapi.json      # the OpenAPI 3.1 document, no token needed
```

| Endpoint | Scope | Answers |
| --- | --- | --- |
| `GET /api/v1/me` | `profile:read` | `{ "id", "name", "email", "role" }` |
| `GET /api/v1/pages` | `pages:read` | The newest 100 live pages: `id`, `title`, `slug`, `excerpt`, `bodyHtml` (sanitized HTML), `publishedAt` |

`/api/me` and `/api/pages`, the paths from before 2.1, answer the same way, for the clients that use them. `/api/v1/pages` lists only the pages of the site whose host the request was sent to.

**Errors** are problem details ([RFC 9457](https://www.rfc-editor.org/rfc/rfc9457)), as `application/problem+json`:

```json
{ "type": "about:blank", "title": "Forbidden", "status": 403, "detail": "This token doesn't have the pages:read scope." }
```

| Status | When |
| --- | --- |
| `401` | No token, a wrong, expired or revoked one, one made on another site, or a suspended owner. Sent with `WWW-Authenticate: Bearer`. |
| `403` | The token lacks the scope, the owner's role no longer allows it, or the site doesn't allow writing that resource. `detail` says which. |
| `422` | Invalid input; `errors` lists each field's messages. |
| `429` | Too many requests. |

**Add an endpoint from a module.** Register it with `cms_module_api::v1` in `api_routes`, which puts it under `/api/v1` behind the token guard, the limits and problem details. Check the scope first in the handler. To give it a scope of its own, implement `ApiHooks` and register it in `extend`; the token form, the settings screen and the checks pick it up while the module is switched on. The examples module does all of this ([modules/examples/src/api.rs](../../modules/examples/src/api.rs)):

```rust
// Cargo.toml: cms-module-api = { path = "../api" }; module.json: "requires": ["api"]
use cms_module_api::guard::require_scope;
use cms_module_api::scopes::{ApiHooks, Scope};

pub const SCOPES: &[Scope] = &[Scope {
    key: "examples:announce",
    title: "Send example announcements",
    description: "Announce on the public examples page, as Admin → Examples does.",
    permission: Some(ANNOUNCE),
}];

impl Module for Examples {
    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn ApiHooks>(self);
    }

    fn api_routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            cms_module_api::v1(route, |route| {
                route.post("/examples/announcements", api::announce);
            });
        }
    }
}

impl ApiHooks for Examples {
    fn api_scopes(&self) -> &'static [Scope] {
        SCOPES
    }
}

pub async fn announce(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewAnnouncement>,
) -> laravel::Result<Json<Value>> {
    require_scope(&user, "examples:announce").await?;
    // …
}
```

A scope whose action isn't `read` is a write scope: it's offered only once staff let the API write to its resource (`examples` here), and tokens that hold it must expire. `require_scope` applies the rules under [Scopes](#scopes); the content's own rules (who may publish what, locks, approvals) are the handler's.

**Test it** the way the module's tests do: make a token through the settings page, then send it. For a write scope, turn writing on first.

```rust
ApiSettings { writing: true, resources: vec!["pages".to_owned()], ..ApiSettings::default() }.save().await?;

let token = app
    .post("/settings/api-tokens")
    .acting_as(&user)
    .with_session(app::testing::sudo())
    .form([("name", "Docs"), ("abilities[]", "pages:read")])
    .await
    .session("api_token_created")
    .and_then(|token| token.as_str().map(str::to_owned))
    .expect("a token was created");

app.get("/api/v1/pages")
    .header("authorization", format!("Bearer {token}"))
    .await
    .assert_ok();
```

## Limits and gotchas

- No endpoint of the API's own writes yet; they come later in 2.1. Staff who want an assistant to change content use the [MCP module](mcp.md).
- Tokens are stored as SHA-256 hashes; a lost token can't be shown again, only replaced.
- A token works only on the site it was made on. Tokens made before 2.1 work on every site, as they did, until they're revoked.
- Changing or resetting a password, an admin setting a new one, signing out other devices or turning on two-factor revokes all of that person's tokens (the module listens for `SignedOutElsewhere`).
- Requests are limited to 120 a minute per address before the token is checked, and 60 a minute per token owner after.
- Accounts must confirm their email before making tokens (`REQUIRE_EMAIL_VERIFICATION`), and tokens can't be managed while an admin is signed in as the person.

## See also

- [Users and security → API tokens](../users-and-security.md#api-tokens) and the API rules in [Business rules](../business-rules.md#api-tokens)
- [modules/api/src/lib.rs](../../modules/api/src/lib.rs), [scopes.rs](../../modules/api/src/scopes.rs), [guard.rs](../../modules/api/src/guard.rs), [settings.rs](../../modules/api/src/settings.rs), [problem.rs](../../modules/api/src/problem.rs), [modules/api/tests/mod.rs](../../modules/api/tests/mod.rs)
