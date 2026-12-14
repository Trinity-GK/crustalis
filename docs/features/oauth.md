# Apps and sign-in (OAuth)

The `oauth` module is the OAuth 2.1 server apps sign people in with. An app sends someone to the site's consent screen. They approve it, and the app gets tokens that act as them, for one server on one site. The mcp module's server takes these tokens ([AI assistants](mcp.md)), so does the API's ([API](api.md)), and any module's server can. The module has no switch. It's installed with the modules that need it, and serves nothing while none of them is on.

## On the site

An app that signs you in opens **Connect <app>?** on the site, after you sign in and confirm your password. The screen says what the app asks for and where you'll return to:

- What comes with the connection is listed with a check mark, such as reading for an AI assistant.
- What's optional has a checkbox, unticked, such as making changes. The app gets it only if you tick it.
- An app staff registered for the site (Admin → Settings → API) is marked "Registered by this site's staff." Others registered themselves, as AI assistants do.
- **Connect** sends you back to the app with a one-time code; **Cancel** sends you back with `access_denied`.

The server the app asks for decides who may connect it. AI assistants, for example, are for staff only, and the API takes only apps staff registered. You disconnect an app where that server lists it: **Settings → AI assistants** or **Settings → API tokens**.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `SCHEDULE_PRUNE` | `0 3 * * *` | When `oauth:prune` deletes expired tokens and connections, and apps that registered themselves and that nobody connected within a day (never the apps staff registered) |

## For developers

**Endpoints.** Discovery at `/.well-known/oauth-authorization-server` (RFC 8414), dynamic client registration at `/api/oauth/register` (RFC 7591, public clients only; staff register apps for the API in the admin instead), the consent screen at `/oauth/authorize`, tokens at `/api/oauth/token` and revocation at `/api/oauth/revoke` (RFC 7009). Each server publishes its own protected-resource document (RFC 9728), such as `/.well-known/oauth-protected-resource/api/mcp`.

**A sign-in, from the app's side:**

```sh
# 1. Register once.
curl -X POST https://example.com/api/oauth/register -H "Content-Type: application/json" \
  -d '{"client_name": "Editor", "redirect_uris": ["https://app.example/callback"]}'
# → 201, { "client_id": "…", … }

# 2. Send the person to the consent screen, with PKCE (S256) and the server the tokens are for:
#    https://example.com/oauth/authorize?response_type=code&client_id=…&redirect_uri=https://app.example/callback
#      &code_challenge=…&code_challenge_method=S256&state=…&scope=mcp:read%20mcp:write
#      &resource=https://example.com/api/mcp
# They come back to https://app.example/callback?code=…&state=…&iss=https://example.com

# 3. Trade the code for tokens.
curl -X POST https://example.com/api/oauth/token \
  -d grant_type=authorization_code -d code=… -d redirect_uri=https://app.example/callback \
  -d client_id=… -d code_verifier=…
# → { "access_token": "cms_oauth_a_…", "refresh_token": "cms_oauth_r_…", "expires_in": 3600, "scope": "mcp:read" }
```

A sign-in is for one server: the one at `resource`, else the one that knows the first scope asked for, else the mcp module's (for MCP clients that say neither). A code is only good for tokens for that server. An app staff registered for one site signs in only there.

**Take the tokens on your module's server.** Implement `OauthHooks` and register it in `extend`, with `cms-module-oauth = { path = "../oauth" }` in Cargo.toml and `"requires": ["oauth"]` in `module.json`. The mcp module's is [modules/mcp/src/scopes.rs](../../modules/mcp/src/scopes.rs):

```rust
use cms_module_oauth::hooks::{Consent, ConsentFuture, ConsentScope, OauthHooks};
use cms_module_oauth::models::OauthClient;

impl Module for Reviews {
    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn OauthHooks>(self);
    }
}

impl OauthHooks for Reviews {
    fn oauth_resource(&self) -> &'static str {
        "/api/reviews"
    }

    fn oauth_scopes(&self) -> Vec<&'static str> {
        vec!["reviews:read", "reviews:write"]
    }

    fn oauth_consent<'a>(&'a self, client: &'a OauthClient, user: &'a User, asked: &'a [String]) -> ConsentFuture<'a> {
        Box::pin(async move {
            // Any app, or only those staff registered: `client.is_registered()`, with the scopes
            // they let it ask for, `client.allowed_scopes()`.
            if !user.can_do(MANAGE).await? {
                return Ok(Err("Only staff who manage reviews can connect apps to them."));
            }
            let mut scopes = vec![ConsentScope { key: "reviews:read", title: "See the reviews.", optional: false }];
            if asked.iter().any(|scope| scope == "reviews:write") {
                scopes.push(ConsentScope { key: "reviews:write", title: "Answer reviews as you.", optional: true });
            }
            Ok(Ok(Consent { scopes, disconnect_at: "You can disconnect it any time under Settings → Reviews." }))
        })
    }
}
```

Then check each request's token and the scope it needs:

```rust
let access = match request.bearer_token() {
    Some(token) => cms_module_oauth::tokens::authenticate(token).await?,
    None => None,
};
let Some(access) = access.filter(|access| access.connection.holds("reviews:read")) else {
    return Err(laravel::abort(401));
};
// access.user is who it acts for; access.connection.name is the app.
```

`authenticate` already refuses expired tokens, tokens made on another site, suspended owners and staff who owe two-factor authentication. The scope check is yours: a token for another server must not work on yours.

Clear expired tokens by hand:

```sh
cargo run -- oauth:prune
```

The module's tests ([tests/mod.rs](../../modules/oauth/tests/mod.rs)) sign in end to end. The mcp module's tests go through the whole flow with an AI assistant.

## Limits and gotchas

- Apps are public clients: no secret. The exact redirect address and the PKCE verifier tie a sign-in to the app. Redirect addresses must be `https`, `http` to `localhost`, `127.0.0.1` or `[::1]`, or an app's own scheme, without a fragment, and match a registered one character for character.
- Codes work once, for 10 minutes. Access tokens last an hour. Refresh tokens last 30 days and work once: a reused one ends the whole connection.
- A connection, and every token it holds, works only on the site it was made on.
- Changing or resetting a password, signing out other devices, turning on two-factor or deleting the account ends every connection.
- An app that connects again to the same site replaces its earlier scopes there.
- Nothing granted (an app that asked only for optional scopes, none ticked) is a refusal: the app gets `access_denied`.
- Before 2.1 the server was part of the mcp module. Its tables were `mcp_clients`, `mcp_connections` and `mcp_tokens`, and a migration renames them, keeping every connection.

## See also

- [AI assistants (MCP)](mcp.md), [API](api.md#on-the-site), [AI assistants](../ai-assistants.md#security), the OAUTH rules in [Business rules](../business-rules.md#apps-and-sign-in-oauth)
- [modules/oauth/src/flow.rs](../../modules/oauth/src/flow.rs), [hooks.rs](../../modules/oauth/src/hooks.rs), [tokens.rs](../../modules/oauth/src/tokens.rs), [handlers/](../../modules/oauth/src/handlers), [resources/js/site/pages/oauth/Authorize.vue](../../modules/oauth/resources/js/site/pages/oauth/Authorize.vue)
