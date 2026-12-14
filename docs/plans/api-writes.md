# Plan: an API that can write

Status: done, released in `v2.1.0`. Steps 1 (scopes, the settings screen, problem details and tokens bound to their site), 2 (content writes with versions and idempotency keys), 3 (media uploads and comment moderation), 4 (apps: the OAuth server is its own `oauth` module, [Apps and sign-in](../features/oauth.md), and staff register apps that use the API), 5 (integrations with service accounts) and 6 (browser websites, write limits and recent writes) ([API](../features/api.md)); see the [roadmap](../roadmap.md#21-an-api-that-can-write). Part of [building blocks](building-blocks.md) (step 10), and useful without any of them: scripts that publish content, an editorial app, an import from another system, a mobile app.

## Today

The api module serves `GET /api/me` and `GET /api/pages`, with personal access tokens that hold read abilities (`profile:read`, `pages:read`). Writing goes through the admin, or through MCP, whose tools (`src/tools`) already create, update, translate, publish and trash content under the person's own permissions, approvals and audit log.

## The rule

**A write through the API is allowed only when all four agree:**

1. **The site allows it.** Writing is off until staff turn it on (Admin → Settings → API), per resource.
2. **The credential allows it.** The token or app holds the scope, such as `pages:write`.
3. **The person allows it.** The token's owner holds the permission, such as `pages.edit` for the type, and passes the same policy as in the admin. A token never grants more than its owner has, and losing a permission or a role takes effect on the next request.
4. **The content allows it.** Publishing rules, approvals, edit locks and validation apply exactly as in the editor.

Every write endpoint calls the same function as its MCP tool, not a copy of it. This is what keeps permissions, approvals, content checks, the audit log and webhooks identical across the admin, MCP and the API. A write that MCP can't do isn't added to the API first.

## Credentials

| Kind | For | Made by | Expiry |
| --- | --- | --- | --- |
| **Personal token** | A person's own scripts | The person, in Settings → API tokens | Write tokens must expire: 90 days by default, at most the limit staff set |
| **App (OAuth 2.1)** | Apps others use, such as a mobile app or an editorial tool | Staff register the app in the admin; people approve it with the consent screen | Short-lived access tokens with refresh tokens, revocable per person and per app |
| **Integration** | Server-to-server, not tied to a person: an import, a sync | Staff, in Admin → API → Integrations | Required expiry, and an optional IP allowlist |

- Apps reuse the OAuth 2.1 server the mcp module ran (PKCE, consent, revocation). It moved into its own `oauth` module, which the mcp and api modules both require, rather than into the api module: a site can switch the API off and keep its AI assistants. Each server says what an app may do there with `OauthHooks`.
- An integration acts as its own **service account**: a user that can't sign in, has a role, and shows in the audit log by its name. Permissions then work the same way for it as for people, with no special path.
- Every credential belongs to one site. A token made on one site is refused on the others.
- Tokens stay hashed (SHA-256), shown once, revoked with a new password or a suspension, and keep their `cms_` prefix so secret scanners can find leaked ones.

## Scopes

`<resource>:<action>`, where the action is `read`, `write`, `publish` or `delete`: `pages:write`, `pages:publish`, `media:write`, `comments:moderate`, `menus:write`.

- Modules declare theirs through a new `api_scopes()` hook (key, title, what it allows, and the permission it needs), so the token form, the consent screen, the OpenAPI document and the checks all read one list.
- `write` creates and changes drafts. `publish` is separate, so a token can draft without being able to put anything live, and reviewers still approve.
- The wildcard `*` stays for read scopes only. New tokens can't get it for writing.
- The token form offers only scopes the person could use: a scope whose permission they lack isn't shown.

## In the admin: Settings → API

A new screen from the api module, for staff with a new `api.manage` permission:

- **Writing:** a switch for the whole API (**Off** by default), then a list of resources (pages per content type, media, comments, menus and each module's) to allow writing to.
- **Who may make write tokens:** the roles, Administrator only by default.
- **Token limits:** the longest lifetime for write tokens, and how many tokens a person can have.
- **Rate limits:** writes per minute per token and per site, separate from reads.
- **Browser apps (CORS):** the origins allowed to write through the API from a browser. Empty by default, so only servers and native apps can. Reading stays open to every origin, as in 2.0: a token is never sent without being asked, and closing reads would break sites that read published content from a browser.
- **Apps:** register an OAuth app (name, redirect URIs, the scopes it may ask for), see who approved it, and revoke it for everyone. Done without the "trusted" switch that would skip the consent screen: everyone approves an app themselves, so a registered app can't act for anyone who never agreed to it.
- **Integrations:** make one (name, role, scopes, expiry, IP allowlist), see when it was last used, and rotate or revoke its token.
- **Tokens:** every token on the site, with its owner, scopes, last use and expiry, and revoke for any of them.
- **Recent writes:** the audit log filtered to API writes, by token or app.
- **Read-only now:** one button that stops every write at once without revoking anything, for an incident.

Settings changes are in the audit log, and turning writing on asks for the password again (sudo mode).

## How requests are handled

- **Versioned paths.** Writes arrive under `/api/v1/…`. The two existing endpoints keep their paths and get `/api/v1` aliases.
- **Bearer only.** The API ignores session cookies, so there's no CSRF exposure, and browsers get CORS only for the origins staff allow.
- **Errors as problem details** (RFC 9457): `401` for no or bad credentials, `403` with the missing scope or permission, `404` for anything the person can't see (never a hint that it exists), `409` for a held edit lock or a stale version, `422` with field errors in the same shape as the admin's forms, `429` with `Retry-After`.
- **No lost updates.** Reads return an `ETag` (the revision). Updates need `If-Match` and get `412` when someone else saved in between. Edit locks held in the admin give `409` with who holds the lock.
- **Safe retries.** `POST` takes an `Idempotency-Key`. Repeating it within 24 hours returns the first answer instead of making a second page.
- **Limits.** JSON bodies up to 1 MB, uploads up to the media limit, at most 100 items per list request, with cursor pagination.
- **Uploads** go through the same checks as the media library: type sniffing, size, metadata such as GPS stripped, and the virus scanner when one is set up.
- **Audit and events.** Every write is in the audit log as the person's or integration's action, `"via": "API (<token or app name>)"`. Webhooks and live updates fire as for admin saves.
- **Answers include content checks** (SEO, readability, links), as MCP's do, so a script can tell what an editor would see.

## First endpoints

| Endpoint | Scope | Same as MCP tool |
| --- | --- | --- |
| `GET /api/v1/content/{type}`, `GET …/{id}` | `pages:read` | `content_list`, `content_get` |
| `POST /api/v1/content/{type}` | `pages:write` | `content_create` |
| `PATCH /api/v1/content/{type}/{id}` | `pages:write` (`pages:publish` to change status) | `content_update` |
| `PUT /api/v1/content/{type}/{id}/translations/{locale}` | `pages:write` | `content_translate` |
| `DELETE /api/v1/content/{type}/{id}` | `pages:delete` (to the trash) | `content_trash` |
| `POST /api/v1/media` | `media:write` | the media library's upload |
| `PATCH /api/v1/comments/{id}` | `comments:moderate` | `comments_moderate` |

Modules add theirs (menus, forms entries, and later submissions, conversations, reviews) through `api_routes` and `api_scopes`, following the same pattern.

## Data changes

- `personal_access_tokens` gains `site_id`, `kind` (personal or integration) and `allowed_ips`, and becomes the api module's table (its migration moves with it). App tokens stay in the oauth module's `oauth_tokens`, whose `oauth_clients` gained `site_id`, `registered_by` and `scopes` for the apps staff register.
- `api_idempotency_keys` belongs to a personal token or an app's connection (`token_id` or `oauth_connection_id`).
- New `api_idempotency_keys` (token, key, request hash, response, created at), cleaned up daily.
- The api settings live in module settings, so they follow the site and appear in the settings export.

## Tests

- The four-way rule, one test each: writing off, a missing scope, a missing permission, a rule in the content (approval or lock). Each answers with its own status and doesn't change anything.
- A token from another site, an expired one, a suspended owner, a revoked app, an IP outside the allowlist.
- Every write endpoint matches its MCP tool's result for the same input.
- `If-Match` conflicts, idempotent retries (same answer, one page), cursor pagination, body and upload limits.
- Audit entries, webhooks and live updates fire for API writes.
- The admin screen: each setting, the kill switch, and that only `api.manage` sees it.
- OpenAPI: every endpoint and scope appears, and the document validates.

## Order

1. Scopes hook, settings screen, problem details and the site binding of tokens (no new writes yet).
2. Content writes over the shared tools, with `If-Match` and idempotency keys.
3. Media uploads and comment moderation.
4. The OAuth server moves out of mcp into the `oauth` module, then staff can register apps and the API takes their tokens (done).
5. Integrations with service accounts (done). Each is a user with `service_account` set, a role on its site only (a `site_roles` row; `users.role` stays `user`) and one token of kind `integration`. Removing one suspends the account rather than deleting it, so the audit log keeps its name.
6. What's left of the admin screen (done): browser apps, write rate limits and the recent writes list. Browser writes are refused on the server from the `Origin` header, so the global CORS answer stays as it was. Audit entries gain a `source` column (`api_token:12`, `api_app:3`) that the list reads. **Read-only now** is the writing switch, which already stops every write at once and keeps every token.

Each step is its own pull request with docs, Japanese strings and tests, and leaves writing off until staff turn it on.
