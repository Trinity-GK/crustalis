# API

The `api` module adds a small read-only JSON API under `/api`, for scripts and apps that need a person's profile or the site's published pages. Requests authenticate with a personal access token the person makes in their account settings.

## In the admin

Nothing to do in the admin. Tokens are made on the site, by each person for themselves:

1. Sign in on the site and open **Settings → API tokens** (`/settings/api-tokens`). It's listed while the module is on. Creating a token asks for your password if you haven't confirmed it in the last three hours ([Sudo mode](sudo-mode.md)).
2. Under **Create a token**, give it a **Name**, tick its **Permissions** (`profile:read`, `pages:read`) and, optionally, **Expires after (days)** (1–365; empty means **Never**).
3. Press **Create token**. Copy it from **Copy your new token now**: "For your security it won't be shown again."
4. **Revoke** stops a token at once. The list shows when each was last used and when it expires.

**API reference** links to `/api/docs`, the reference page built from the OpenAPI document.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `API_ENABLED` | `true` | Serve `/api/me`, `/api/pages`, the docs and Settings → API tokens |

Remove it with `npm run module:remove api`. The `personal_access_tokens` table comes from a core migration, so it stays either way.

## For developers

**Call the API**

```sh
curl -H "Authorization: Bearer cms_…" https://example.com/api/me
curl -H "Authorization: Bearer cms_…" https://example.com/api/pages
curl https://example.com/api/openapi.json      # the OpenAPI 3.1 document, no token needed
```

| Endpoint | Ability | Answers |
| --- | --- | --- |
| `GET /api/me` | `profile:read` | `{ "id", "name", "email", "role" }` |
| `GET /api/pages` | `pages:read` | The newest 100 live pages: `id`, `title`, `slug`, `excerpt`, `bodyHtml` (sanitized HTML), `publishedAt` |

A token without the endpoint's ability gets `403`; a missing, wrong or expired token, or a suspended owner, gets `401`. `/api/pages` lists only the pages of the site whose host the request was sent to ([Multi-site](multi-site.md)).

**Add an endpoint from a module.** Put it in `api_routes`, behind the same guard, and check the ability in the handler, as [modules/api/src/lib.rs](../../modules/api/src/lib.rs) and [endpoints.rs](../../modules/api/src/endpoints.rs) do:

```rust
fn api_routes(&self, route: &mut Router, role: AppRole) {
    if role.serves_site() {
        route
            .middleware((
                Throttle::per_minute(120).bucket("api-address"),
                Authenticate::via::<ApiTokens>(),
                Throttle::per_minute(60).bucket("api"),
            ))
            .group(|route| {
                route.get("/me", endpoints::me);
            });
    }
}

pub async fn me(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Me>> {
    laravel::abort_unless(token_can("profile:read"), 403)?;
    // …
}
```

Routes in `api_routes` are mounted under `/api`. The two abilities are fixed in `tokens::ABILITIES`; a new ability needs adding there and to the token form's validation.

**Test it** the way the module's tests do: make a token through the settings page, then send it.

```rust
let token = app
    .post("/settings/api-tokens")
    .acting_as(&user)
    .with_session(app::testing::sudo())
    .form([("name", "Docs"), ("abilities[]", "pages:read")])
    .await
    .session("api_token_created")
    .and_then(|token| token.as_str().map(str::to_owned))
    .expect("a token was created");

app.get("/api/pages")
    .header("authorization", format!("Bearer {token}"))
    .await
    .assert_ok();
```

## Limits and gotchas

- Read-only: there are no endpoints that write. Staff who want an assistant to change content use the [MCP module](mcp.md) instead.
- At most 10 tokens per person. Tokens are stored as SHA-256 hashes; a lost token can't be shown again, only replaced.
- Changing or resetting a password, an admin setting a new one, signing out other devices or turning on two-factor revokes all of that person's tokens (the module listens for `SignedOutElsewhere`).
- Requests are limited to 120 a minute per address before the token is checked, and 60 a minute per token owner after.
- Accounts must confirm their email before making tokens (`REQUIRE_EMAIL_VERIFICATION`), and tokens can't be managed while an admin is signed in as the person.

## See also

- [Users and security → API tokens](../users-and-security.md#api-tokens) and API rules in [Business rules](../business-rules.md#operations)
- [modules/api/src/lib.rs](../../modules/api/src/lib.rs), [modules/api/src/tokens.rs](../../modules/api/src/tokens.rs), [modules/api/src/guard.rs](../../modules/api/src/guard.rs), [modules/api/tests/mod.rs](../../modules/api/tests/mod.rs)
