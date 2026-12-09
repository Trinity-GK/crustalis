# AI assistants (MCP)

The `mcp` module (installed by default; off with `MCP_ENABLED=false`) lets Claude and other AI assistants work in the CMS as the person who connected them. It is a [Model Context Protocol](https://modelcontextprotocol.io) server at `/api/mcp` on the site's address. An assistant can find content, write drafts, fix alt text, check the audit log, moderate comments and more. It works through the same services, permission checks, publishing rules and approvals as the admin panel.

## Connecting

Only staff (people with `admin.access`) can connect an assistant. Under **Settings → AI assistants** they find the server's address and their connections.

**Claude (claude.ai, Desktop, mobile):** add the address, for example `https://example.com/api/mcp`, as a custom connector under Settings → Connectors. Claude opens the CMS's sign-in. You sign in as usual (with two-factor authentication), and a consent screen shows the app's name and where it returns to. You choose whether it may make changes or only read.

**Claude Code and other clients:** these can sign in the same way. Or create a personal token under Settings → AI assistants (name, read or read-and-change, expiry of 1–365 days). The token is shown once, with the command to add it:

```
claude mcp add --transport http cms https://example.com/api/mcp --header "Authorization: Bearer cms_mcp_p_…"
```

Each connection is listed with what it may do and when it was last used. **Disconnect** ends it at once.

## What an assistant can do

The tools are listed in `tools/list`. Each assistant only gets the tools its person's permissions allow; a read-only connection gets no tools that change anything. The kernel offers:

| Tool | What it does | Needs |
| --- | --- | --- |
| `site_overview` | The site, content types, installed modules and what you may do | staff |
| `content_list`, `content_get` | Find pages, posts and other types; read one with its fields, translations, pending changes and content checks | staff |
| `content_create`, `content_update`, `content_trash` | Write and save content. A draft is the default; publishing follows the same rules and approvals as the editor | write, and the type's permissions |
| `media_list`, `media_update` | The media library (for example images missing alt text), and alt text and captions | `media.manage` |
| `menus_get` | The site's menus | `menus.manage` |
| `users_list` | People and their roles | `users.manage` |
| `audit_log` | Recent audit entries | `audit.view` |
| `settings_get` | The site's settings | `settings.manage` |
| `system_status` | Jobs, backups and module checks | `system.manage` |

Modules add their own tools, such as comment moderation, form submissions, redirects, analytics, broken links, the content calendar, preview links and webhooks. Each module's tools are offered only while the module is switched on.

Everything an assistant changes is in the audit log as its person's action, marked `"via": "AI assistant (<name>)"`.

## Security

- **OAuth 2.1** as the MCP authorization spec asks:
  - discovery at `/.well-known/oauth-protected-resource` and `/.well-known/oauth-authorization-server`;
  - dynamic client registration at `/api/oauth/register` (public clients only, 20 an hour per address);
  - the authorization-code grant with PKCE (S256 only);
  - a `resource` check, and `iss` in the redirect;
  - revocation at `/api/oauth/revoke`.
- **Redirect addresses.** A redirect address must be `https`, `http` back to this computer (`localhost`, `127.0.0.1`, `[::1]`), or an app's own scheme. It may not have a fragment, and the redirect must match a registered address character for character. A sign-in with an unknown app or address shows an error and never redirects.
- **Tokens.** Codes work once, for 10 minutes. Access tokens last an hour. Refresh tokens last 30 days and work once: a reused one ends the whole connection. Only SHA-256 hashes of tokens are stored.
- **When access ends.** Changing or resetting a password ends every connection, and so does deleting the account. Tokens stop working while their owner is suspended, or is staff who owes two-factor authentication (`REQUIRE_STAFF_2FA`).
- **Rate limits.** `/api/mcp` is limited to 240 requests a minute per address.

## Writing tools for a module

A module offers tools with the `tools()` hook. See [module-api.md](module-api.md#ai-tools).
