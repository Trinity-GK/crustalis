# AI assistants (MCP)

The `mcp` module lets AI assistants (MCP clients) work in the CMS as the person who connected them. It is a [Model Context Protocol](https://modelcontextprotocol.io) server at `/api/mcp` on the site's address. An assistant can find and draft content, fix alt text, read the audit log, moderate comments and more, through the same permission checks, publishing rules and approvals as the admin.

## In the admin

Connections are made on the public site, in your account: **Settings → AI assistants** (`/settings/ai-assistants`). Only staff (people with `admin.access`) can connect an assistant.

**Connect an assistant that signs in**

1. Under **Connect an assistant**, press **Copy** next to the server's address, such as `https://example.com/api/mcp`.
2. In the assistant, add it as a custom connector (or MCP server).
3. The assistant opens the CMS's sign-in. Sign in as usual, with your two-factor code.
4. The consent screen asks **Connect <app>?** and says where you'll return to. Tick **Allow changes (otherwise it may only read)** if the assistant may write, then press **Connect**.

**Make a personal token** (for clients that can't sign in themselves)

1. Under **Create a token**, give it a **Name**, tick **Allow changes** if it may write, and set **Expires after (days)** (1 to 365).
2. Press **Create token** and confirm your password if asked.
3. Copy the token from **Copy your new token now**: it isn't shown again. The **Send it as this header:** line has the `Authorization` header with the token filled in.

Each connection is listed as **App** or **Token**, with **Reads only** or **Reads and makes changes**, when it was last used and when it expires. **Disconnect** ends it at once.

Everything an assistant changes is in the audit log as your action, marked `"via": "AI assistant (<name>)"`.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `MCP_ENABLED` | `true` | Serve `/api/mcp`, the OAuth endpoints and **Settings → AI assistants**. `false` makes them all `404` |
| `SCHEDULE_PRUNE` | `0 3 * * *` | `mcp:prune` runs with the core's pruning |
| `REQUIRE_STAFF_2FA` | `true` | Tokens stop working while their staff owner owes two-factor authentication |

The module adds no permission: an assistant gets the tools its person's permissions allow. Remove it with `npm run module:remove mcp`; its tables (`mcp_clients`, `mcp_connections`, `mcp_tokens`) stay.

## For developers

**A client with a personal token:** most MCP clients take a server entry like this:

```json
{ "mcpServers": { "cms": { "type": "http", "url": "https://example.com/api/mcp", "headers": { "Authorization": "Bearer cms_mcp_p_…" } } } }
```

**Any client, by hand.** The endpoint takes one JSON-RPC message per `POST`:

```sh
curl https://example.com/api/mcp \
  -H "Authorization: Bearer cms_mcp_p_…" \
  -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}'

curl https://example.com/api/mcp \
  -H "Authorization: Bearer cms_mcp_p_…" \
  -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"content_create","arguments":{"type":"page","title":"From an assistant","body":"Hello"}}}'
```

A tool's failure comes back as a result with `"isError": true`, its message saying what went wrong. Batches (a JSON array) are refused; notifications get `202`. The server speaks protocol versions `2025-06-18`, `2025-03-26` and `2024-11-05`.

**OAuth discovery** for clients that sign in: `/.well-known/oauth-protected-resource` and `/.well-known/oauth-authorization-server`, dynamic registration at `/api/oauth/register`, tokens at `/api/oauth/token`, revocation at `/api/oauth/revoke`. Authorization codes need PKCE with S256.

**Tools.** The kernel offers `site_overview`, `users_list`, `audit_log`, `settings_get` and `system_status`; the media module offers `media_list` and `media_update`. The pages module offers the content tools: `content_list`, `content_get`, `content_create`, `content_update`, `content_trash` and others for translations, revisions, approvals, the trash, tags, content types and globals ([the full list](../ai-assistants.md)). Each switched-on module adds its own, such as `comments_moderate`, `redirects_create` or `preview_link_create`; their pages list them. A module declares tools with the `tools()` hook ([module-api.md](../module-api.md#ai-tools)). The [API](api.md)'s content endpoints run the same code as the content tools, for scripts and apps with a personal token.

Clear expired tokens and unused apps by hand:

```sh
cargo run -- mcp:prune
```

In tests, call the endpoint as the module's own tests do ([tests/mod.rs](../../modules/mcp/tests/mod.rs)):

```rust
async fn rpc(app: &Application, token: &str, method: &str, params: Value) -> Value {
    app.post("/api/mcp")
        .header("authorization", format!("Bearer {token}"))
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }))
        .await
        .assert_ok()
        .json()
}
```

## Limits and gotchas

- A read-only connection gets no tools that create, change or remove anything, and can't call them.
- Access tokens last an hour; refresh tokens 30 days and work once: reusing one ends the whole connection.
- Changing or resetting your password, or deleting your account, ends every connection. Suspension stops them too.
- A connection works only on the site it was made on.
- Each connection may make 120 requests a minute; each address 600 a minute to `/api/mcp`.
- Redirect addresses must be `https`, `http` to `localhost`, `127.0.0.1` or `[::1]`, or an app's own scheme, and match a registered one exactly.

## See also

- [AI assistants](../ai-assistants.md), MCP rules in [Business rules](../business-rules.md#ai-assistants-mcp), [Audit log](audit-log.md)
- [modules/mcp/src/handlers/messages.rs](../../modules/mcp/src/handlers/messages.rs), [modules/mcp/src/oauth.rs](../../modules/mcp/src/oauth.rs), [src/tools](../../src/tools)
