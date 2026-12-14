# API

The `api` module adds a JSON API under `/api/v1`, for scripts and apps that work with a person's profile or the site's content: they list, read, create, change, translate and trash pages, posts and other items. Requests authenticate with a personal access token the person makes in their account settings, with the token of an app staff registered, which people connect by approving it ([OAuth](oauth.md)), or with an integration's token, for a server rather than a person. A token works only on the site it was made on, and its scopes decide what it may do.

The API reads until staff let it write (**Admin → Settings → API**), and even then a token can only ever do what its owner's role allows. How 2.1 got here is in [docs/plans/api-writes.md](../plans/api-writes.md).

## In the admin

**Settings → API** (`/admin/api`) is for staff with **Manage the API** (`api.manage`). It asks for your password as it opens if you haven't confirmed it in the last three hours ([Sudo mode](sudo-mode.md)). Each change is in the audit log.

- **Let the API write on this site**: off by default. Off stops every write at once and keeps the settings and every token. Turning it on is logged as "Let the API write to pages".
- **What it may write**: the resources that have write scopes, such as `pages` (from the scopes of the modules that are switched on). A token needs the resource's scope as well, such as `pages:write`.
- **Who may make tokens that write**: the roles whose members may give a token write scopes and write with it. Only `admin` until you choose others. Taking a role off stops its tokens writing at once. Everyone else can still make tokens that read.
- **Longest a token that writes lasts (days)**: 90 by default, at most 365. Tokens that only read may last up to a year, or never expire.
- **Most tokens per person**: 10 by default, per site.
- **Writes a minute per token or app**: 30 by default, from 1 to 600. Each personal token, integration and person's connection to an app has its own count.
- **Writes a minute on this site**: 300 by default, from 1 to 6,000: every token and app together. A token over its own limit doesn't use up the site's. Over either limit, a write gets `429` with `Retry-After`. Reads aren't counted here.
- **Websites that may write from a browser**: one address per line, such as `https://app.example.com` (`https`, or `http` for `localhost`, `127.0.0.1`, `[::1]` and `.localhost` or `.test` names; no path, no wildcard). Empty by default, so only servers and apps can write. A write sent from a page on any other website is refused with "This site doesn't let pages on https://… write through the API." The site's own pages, servers and native apps (which send no `Origin`) aren't asked. Reading works from any website, as before.
- **Apps**: apps others use, such as a mobile app or an editorial tool, that sign people in with OAuth. **Register an app** asks for its **Name** (shown on the consent screen), its **Redirect addresses** (one per line: `https`, `http` to `localhost`, `127.0.0.1` or `[::1]`, or the app's own scheme, without a fragment) and **What it may ask for** (its scopes). Give its developers the **Client ID**; apps have no secret. Each app lists who connected it, with what scopes and when it was last used. The pencil changes it: scopes you take away stop working on its tokens at once. **Disconnect everyone** ends every connection and keeps the app, so people can approve it again; the bin removes the app and disconnects everyone.
- **Integrations**: access for a server rather than a person, such as an import or a sync. **Make an integration** asks for its **Name** (the audit log shows its changes under it), its **Role** on this site (any but Administrator, and none that may do more than you), its **Scopes** (only those its role could put on a token of its own, writing only where the API may write and only for the roles that may write), **Addresses it works from** (one address such as `203.0.113.7` or range such as `10.0.0.0/8` per line, IPv4 and IPv6; empty for anywhere) and **Expires after (days)** (required; a token that writes lasts at most the site's limit). Its token is shown once: "Copy the new token now". Each integration shows its role, scopes, addresses, last use and expiry, in amber when it runs out within two weeks. **Rotate** makes a new token with a new expiry and stops the old one at once. The pencil changes its name, role, scopes and addresses. The bin removes it: its token stops at once and its account is suspended, so the audit log keeps its name; delete the account under **Users** if you like.
- **Tokens that work on this site**: everyone's tokens here, apart from integrations', with their owner, scopes (write scopes in amber), last use and expiry, never the token itself. The bin revokes one at once, for a token that leaked or a person who left.
- **Recent writes**: the latest 50 changes made through the API, from the audit log, with the token or app as it was named then, whose account it was and when. The menu narrows it to one integration, app or token. The audit log narrows to one too: `/admin/audit?source=api_token:12` (or `api_app:3`).

Each site has its own settings ([Multi-site](multi-site.md)).

## On the site

Tokens are made by each person for themselves:

1. Sign in on the site and open **Settings → API tokens** (`/settings/api-tokens`). It's listed while the module is on. Creating a token asks for your password if you haven't confirmed it recently.
2. Under **Create a token**, give it a **Name**, tick its **Permissions** and, optionally, **Expires after (days)** (1–365; empty means **Never**). Only the scopes your role allows here are listed, and the write scopes only once staff let the API write. A token that can write must expire, within the site's limit.
3. Press **Create token**. Copy it from **Copy your new token now**: "For your security it won't be shown again."
4. **Revoke** stops a token at once. The list shows this site's tokens, when each was last used and when it expires.

**Connect an app.** An app staff registered sends you to the site's consent screen, **Connect <app>?**, marked "Registered by this site's staff." Sign in and confirm your password. Reading comes with the connection; writing is a checkbox, unticked, and only what you could put on a token of your own is offered. **Connect** sends you back to the app. Your apps are under **Connected apps** on Settings → API tokens, with their scopes and last use; **Disconnect** stops one at once.

**API reference** links to `/api/docs`, the reference page built from the OpenAPI document.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `API_ENABLED` | `true` | Serve the API under `/api`, its docs, Settings → API tokens and Admin → Settings → API |
| `SCHEDULE_API_PRUNE` | `20 4 * * *` | When `api:prune` deletes the answers kept a day for `Idempotency-Key` retries (cron, UTC; `off` stops it) |

Remove it with `npm run module:remove api`. Its tables, `personal_access_tokens` and `api_idempotency_keys`, stay, since migrations only go forward.

## Scopes

A scope is `<resource>:<action>`. The ones the API itself offers:

| Scope | Allows | The owner needs |
| --- | --- | --- |
| `profile:read` | Their name, email address and role | Nothing |
| `pages:read` | Live pages, and the items of each content type the owner may view in the admin, drafts included | Nothing |
| `pages:write` | Creating pages, posts and other items, changing and translating them | `pages.edit` |
| `pages:publish` | Publishing, scheduling and unpublishing, and changing live items directly | `pages.publish` |
| `pages:delete` | Moving to the trash | `pages.delete` |
| `media:write` | Uploading images and documents to the media library | `media.manage` |
| `comments:moderate` | The moderation queue: listing comments, approving them, marking them as spam, holding them again (while the comments module is on) | `comments.moderate` |

The `pages` scopes cover every content type; what an item of a type needs beyond that is the type's own permission (`posts.edit` for posts, and so on), as in the admin. The write scopes are offered once staff let the API write to their resource (`pages`, `media`, `comments`). Other modules add theirs (see below). A request may use a scope only while all of these hold, checked on every request:

1. the token holds the scope;
2. the token's owner still holds the scope's permission on this site;
3. for a write, staff let the API write to the scope's resource here, and the owner's role is one that may write.

An app's token holds what the person granted, of what staff still let the app ask for: the same four checks apply to it, and taking a scope off the app stops it at once.

Tokens made before 2.1 may hold `*`. It still reads everything, and never writes: a write needs its scope named.

A token without `pages:publish` never changes what visitors see, even when its owner could: its changes to a live item, and translations of one, wait for an editor's approval, and it can't change an item's status. Live posts and entries of other types, which have no approvals yet, can't be changed without it.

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

**Sign people in with an app.** Ask staff to register it under Admin → Settings → API, then use the authorization-code flow with PKCE (S256) against the [oauth module](oauth.md), naming the API as the `resource`:

```sh
# Send the person to:
#   https://example.com/oauth/authorize?response_type=code&client_id=…&redirect_uri=https://app.example/callback
#     &code_challenge=…&code_challenge_method=S256&state=…&scope=pages:read%20pages:write
#     &resource=https://example.com/api/v1
# Then trade the code:
curl -X POST https://example.com/api/oauth/token \
  -d grant_type=authorization_code -d code=… -d redirect_uri=https://app.example/callback \
  -d client_id=… -d code_verifier=… -d resource=https://example.com/api/v1
# → { "access_token": "cms_oauth_a_…", "refresh_token": "cms_oauth_r_…", "expires_in": 3600, "scope": "pages:read" }
curl -H "Authorization: Bearer cms_oauth_a_…" https://example.com/api/v1/me
```

The access token lasts an hour; trade the refresh token for a new pair (`grant_type=refresh_token`), once each. A `401` names where to sign in: `WWW-Authenticate: Bearer resource_metadata="…/.well-known/oauth-protected-resource/api/v1"` (RFC 9728), and the OpenAPI document describes the flow as the `app` security scheme. Writes are audited `"via": "API (<app name>)"`, and an `Idempotency-Key` belongs to the connection, so it survives the token's hourly change.

**Content.** Pages, posts and the items of every other content type, under `/api/v1/content/{type}` (`page`, `post`, …). These do what the AI assistant's content tools do ([MCP](mcp.md)), through the same code. So the same permissions, checks, approvals, locks, audit entries, webhooks and live updates apply. The audit log names the token: `"via": "API (Importer)"`.

| Endpoint | Scope | Same as MCP tool |
| --- | --- | --- |
| `GET /api/v1/content/{type}` | `pages:read` | `content_list` |
| `GET /api/v1/content/{type}/{id}` | `pages:read` | `content_get` |
| `POST /api/v1/content/{type}` | `pages:write` (`pages:publish` to create it published) | `content_create` |
| `PATCH /api/v1/content/{type}/{id}` | `pages:write` (`pages:publish` to change `status`) | `content_update` |
| `PUT /api/v1/content/{type}/{id}/translations/{locale}` | `pages:write` | `content_translate` |
| `DELETE /api/v1/content/{type}/{id}` | `pages:delete` | `content_trash` |

```sh
# Create a draft. A retry with the same Idempotency-Key within 24 hours gets the first answer.
curl -X POST https://example.com/api/v1/content/page \
  -H "Authorization: Bearer cms_…" -H "Idempotency-Key: import-2027-01-13-42" \
  -H "Content-Type: application/json" \
  -d '{"title": "Spring sale", "body": "Everything **half** price.", "tags": ["sale"]}'
# → 201, Location: /api/v1/content/page/42, ETag: "2027-01-13T09:30:00Z", the item

# Change it: send only what changes, with the ETag you read.
curl -X PATCH https://example.com/api/v1/content/page/42 \
  -H "Authorization: Bearer cms_…" -H 'If-Match: "2027-01-13T09:30:00Z"' \
  -H "Content-Type: application/json" -d '{"title": "Spring sale: half price"}'
# → 200, { "result": "saved", "item": {…} } and the new ETag
```

**Media.** `POST /api/v1/media` (`media:write`) uploads a file as a multipart form: `file`, with an optional `alt` and `folder_id`. It goes through the code Admin → Media uses, so it takes what the library takes (images, and documents whose content matches their type, up to 10 MB), saves images again without their metadata (GPS position included) and records the upload in the audit log. The answer is `201` with the file's `id`, for a page's image or a field, and its addresses. An `Idempotency-Key` makes retries safe, as for content.

```sh
curl -X POST https://example.com/api/v1/media \
  -H "Authorization: Bearer cms_…" -H "Idempotency-Key: photo-42" \
  -F "file=@harbour.jpg" -F "alt=The harbour at dawn"
# → 201, { "id": 7, "mime": "image/jpeg", "width": 2400, "urls": { "original": …, "large": …, "thumb": … }, … }
```

**Comments.** While the comments module is on, `GET /api/v1/comments` lists the moderation queue (`status` `pending` by default, or `approved` or `spam`, with `limit` and `offset`) with how many have each status, and `PATCH /api/v1/comments/{id}` with `{"status": "approved"}` (or `spam` or `pending`) moderates one. Both need `comments:moderate` and run the comments module's own tools (`comments_list`, `comments_moderate`), so they are the same as Admin → Comments, audit entries included. With the module off, both are `404` and the scope isn't offered.

- **Reading.** A list comes newest first, `limit` (up to 100, 20 by default) at a time, filtered by `status` and `search`. Its `next_cursor` goes in `cursor` for the next ones and is `null` after the last. An item comes with its Markdown body, fields, tags, translations (each with its own `version`) and what the SEO, readability and link checks find, and with an `ETag`. Sending that in `If-None-Match` gets `304` while the item is unchanged.
- **Versions.** A `PATCH` needs the item's `ETag` in `If-Match`; `If-Match: *` overwrites whatever is saved. A `DELETE` takes one too, optionally. A translation's version is the `version` in the item's `translations`. A `PUT` without `If-Match` only creates a translation, and `*` replaces whatever is saved.
- **Answers to a write** say what happened: `"result": "saved"`, or `"sent_for_approval"` when an editor has to approve it, with the item as it is now and its new `ETag`.
- **Safe retries.** A `POST` with an `Idempotency-Key` (1 to 255 characters, new for each request) runs once. Sending it again within 24 hours answers as the first time, with `Idempotent-Replayed: true`. Sending it with a different body is refused, and so is a retry while the first is still running (`409`). A request that failed keeps nothing, so it can be fixed and sent again with the same key. Each token has its own keys. `api:prune` deletes them after a day (`SCHEDULE_API_PRUNE`).

**Errors** are problem details ([RFC 9457](https://www.rfc-editor.org/rfc/rfc9457)), as `application/problem+json`:

```json
{ "type": "about:blank", "title": "Forbidden", "status": 403, "detail": "This token doesn't have the pages:read scope." }
```

| Status | When |
| --- | --- |
| `304` | The item hasn't changed since the `ETag` in `If-None-Match`. |
| `400` | A `cursor` this API didn't give out, or an `Idempotency-Key` that's empty or too long. |
| `401` | No token, a wrong, expired or revoked one, one made on another site, or a suspended owner. Sent with `WWW-Authenticate: Bearer`. |
| `403` | The token lacks the scope, the owner's role no longer allows it, or the site doesn't allow writing that resource. `detail` says which. |
| `404` | No such content type, or no such item of that type on this site (items in the trash included), a language the site doesn't have, or a comment that isn't on this site's pages. |
| `409` | Someone is editing the item in the admin (`detail` says who), or a request with this `Idempotency-Key` is still running. |
| `412` | Someone saved the item (or translation) after the version in `If-Match`. Read it again and resend your changes. |
| `413` | The body is larger than 1 MB (11 MB for an upload). |
| `422` | Invalid input; `errors` lists each field's messages, in the admin forms' shape. An upload the library doesn't take is refused on `file`. |
| `428` | A `PATCH` without `If-Match`. |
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

- An integration is a **service account**: an account that can't sign in (with a password, a link, a passkey, a linked account or a carried-over session), can't be impersonated, gets no staff notices, and is marked "Service account" under Users. Its role is set for its site only; everywhere else it's a plain user. What it may do follows its role on every request, as for people: take a permission from the role, or the role from those that may write, and the integration loses it at once.
- An integration's token is refused from an address it doesn't list. Behind a proxy, set `TRUSTED_PROXIES` so the API sees the client's address rather than the proxy's.
- Only apps staff registered for this site use the API. An app that registered itself (as AI assistants do) can't: its consent screen says "Only apps this site's staff registered can use the API."
- There are no trusted apps that skip the consent screen: everyone approves an app themselves, with their password confirmed.
- A write's JSON body may be up to 1 MB, and an upload 10 MB. A list returns at most 100 items.
- Tokens are stored as SHA-256 hashes; a lost token can't be shown again, only replaced.
- A token works only on the site it was made on. Tokens made before 2.1 work on every site, as they did, until they're revoked.
- Changing or resetting a password, an admin setting a new one, signing out other devices or turning on two-factor revokes all of that person's tokens and disconnects their apps (the api and oauth modules listen for `SignedOutElsewhere`).
- Requests are limited to 120 a minute per address before the token is checked, and 60 a minute per token owner after. Writes count toward those as well as toward the write limits staff set.
- **Browsers.** The API answers every website's preflight (CORS is open on `api/*`, without cookies), so a page on an unlisted website sees the `403` and its reason rather than a CORS error. The refusal is on the server, from the `Origin` header browsers send with every write, so it doesn't depend on the browser.
- Accounts must confirm their email before making tokens (`REQUIRE_EMAIL_VERIFICATION`), and tokens can't be managed while an admin is signed in as the person.

## See also

- [Users and security → API tokens](../users-and-security.md#api-tokens) and the API rules in [Business rules](../business-rules.md#api-tokens)
- [modules/api/src/lib.rs](../../modules/api/src/lib.rs), [scopes.rs](../../modules/api/src/scopes.rs), [guard.rs](../../modules/api/src/guard.rs), [settings.rs](../../modules/api/src/settings.rs), [problem.rs](../../modules/api/src/problem.rs), [content.rs](../../modules/api/src/content.rs), [media.rs](../../modules/api/src/media.rs), [comments.rs](../../modules/api/src/comments.rs), [idempotency.rs](../../modules/api/src/idempotency.rs), [apps.rs](../../modules/api/src/apps.rs), [admin/apps.rs](../../modules/api/src/admin/apps.rs), [connected_apps.rs](../../modules/api/src/connected_apps.rs), [admin/integrations.rs](../../modules/api/src/admin/integrations.rs), [writes.rs](../../modules/api/src/writes.rs), [modules/api/tests/mod.rs](../../modules/api/tests/mod.rs), [tests/content.rs](../../modules/api/tests/content.rs), [tests/media.rs](../../modules/api/tests/media.rs), [tests/comments.rs](../../modules/api/tests/comments.rs), [tests/apps.rs](../../modules/api/tests/apps.rs), [tests/integrations.rs](../../modules/api/tests/integrations.rs), [tests/writes.rs](../../modules/api/tests/writes.rs)
