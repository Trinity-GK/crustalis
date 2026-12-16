# AI assistants (MCP)

The `mcp` module (installed by default; off with `MCP_ENABLED=false`) lets AI assistants (MCP clients) work in the CMS as the person who connected them. It is a [Model Context Protocol](https://modelcontextprotocol.io) server at `/api/mcp` on the site's address. An assistant can find content, write drafts, fix alt text, check the audit log, moderate comments and more. It works through the same services, permission checks, publishing rules and approvals as the admin panel.

Staff can also ask an assistant inside the admin, on any page, with the same tools and no setup beyond an AI provider: the [assistant module](features/assistant.md).

## Connecting

Only staff (people with `admin.access`) can connect an assistant. Under **Settings → AI assistants** they find the server's address and their connections.

**Assistants that sign in:** add the address, for example `https://example.com/api/mcp`, as a custom connector (or MCP server) in the assistant's settings. It opens the CMS's sign-in. You sign in as usual (with two-factor authentication), and a consent screen shows the app's name and where it returns to. It may only read unless you tick "Allow changes".

**Other clients:** these can sign in the same way. Or create a personal token under Settings → AI assistants (name, read or read-and-change, expiry of 1–365 days). The token is shown once, with the header to send:

```
Authorization: Bearer cms_mcp_p_…
```

Each connection is listed with what it may do and when it was last used. **Disconnect** ends it at once.

## What an assistant can do

The tools are listed in `tools/list`. Each assistant only gets the tools its person's permissions allow; a read-only connection gets no tools that change anything. The kernel offers:

| Tool | What it does | Needs |
| --- | --- | --- |
| `site_overview` | The site, content types (with the pages module), installed modules and what you may do. Modules add sections through the `site_overview` hook | staff |
| `users_list` | People and their roles | `users.manage` |
| `audit_log` | Recent audit entries | `audit.view` |
| `settings_get` | The site's settings | `settings.manage` |
| `system_status` | Jobs, backups and module checks | `system.manage` |

Modules add their own, offered only while the module is switched on. The media module offers `media_list` (the library, for example images missing alt text) and `media_update` (alt text and captions), with `media.manage`. The pages module offers the content tools:

| Tool | What it does | Needs |
| --- | --- | --- |
| `content_list`, `content_get` | Find pages, posts and other types; read one with its fields, translations, pending changes and content checks | staff |
| `content_create`, `content_update`, `content_trash` | Write and save content. A draft is the default; publishing follows the same rules and approvals as the editor | write, and the type's permissions |
| `content_translate` | Add or replace a translation, with the type's text fields in that language | write, and the type's edit permission |
| `content_revisions`, `content_restore` | An item's earlier versions (of the original or a translation), and putting one back | the type's view and edit permissions |
| `changes_list`, `changes_get`, `changes_review` | Edits to live pages waiting for approval: publishers see and approve or reject everyone's, others see and withdraw their own | publishing, to approve |
| `trash_list`, `trash_restore` | The trash, and taking an item out of it | the type's delete permission, to restore |
| `tags_list` | The site's tags, most used first | staff |
| `content_types_define`, `content_types_remove` | Add, change or remove a content type of this site, as Admin → Content model does | `content_model.manage` |
| `globals_list`, `globals_update` | The site's globals (company details, footer text…) with their values per language, and filling them in | staff; `globals.edit` to fill in |
| `globals_define`, `globals_remove` | Add, change or remove a global | `content_model.manage` |

The other modules:

| Module | Tools |
| --- | --- |
| analytics | `analytics_summary` |
| calendar | `calendar_upcoming` |
| comments | `comments_list`, `comments_moderate` |
| reports | `reports_list`, `reports_resolve` (with the subject's actions or none; not suspending) |
| profiles | `profiles_list`, `profiles_hide` (hide or show again) |
| consent | `consent_scripts_list` (read only: a person adds scripts that run for visitors) |
| contact | `contact_messages_list` |
| email | `email_templates`, `email_template_check`, `email_template_save` |
| examples | `examples_recipes_find`, a tool to copy from |
| csp_reports | `csp_reports_list` |
| forms | `forms_list`, `forms_submissions` |
| link_checker | `broken_links_list` |
| menus | `menus_get`, `menus_add_item`, `menus_remove_item` |
| newsletter | `newsletter_overview`, `newsletter_campaign_draft` |
| notifications | `notifications_list`, `notifications_mark_read` (your own) |
| plugins | `plugins_list`, `plugins_switch`, `plugins_configure`, `plugins_call` (a plugin's own tools) |
| previews | `preview_link_create` |
| redirects | `redirects_list`, `redirects_create`, `redirects_delete`, `redirects_not_found` |
| sitemap | `sitemap_pages`, `sitemap_choose` (leave pages or groups out, add addresses) |
| webhooks | `webhooks_list` |

### Modules without tools

These modules offer no tools, on purpose. A test (`mcp_19` in `modules/mcp/tests`) holds every module in this repository to either offering tools or being listed here.

| Module | Why |
| --- | --- |
| `admin` | It's the panel people click through; the kernel's `site_overview`, `settings_get`, `audit_log` and `system_status` already give an assistant what its screens show, and changing settings, email delivery or sites stays with staff. |
| `accounts` | The kernel's `users_list` already lists people and their roles; changing accounts, roles and passwords, or viewing the site as someone, stays with staff in the admin. |
| `accessibility` | Staff read its findings under Admin → Accessibility, and every page an assistant saves is checked again. |
| `assistant` | It's an assistant itself: it calls the other modules' tools as the person using it, and has nothing of its own for another assistant to use. |
| `ai` | Its suggestions go to staff in the editor; an assistant connected over MCP writes its own text. Its provider key is a secret setting an assistant never sees. |
| `api` | Its personal access tokens are credentials; an assistant never makes or sees them. |
| `bookings` | Bookings hold people's names, contact details and times, so they stay in the admin. |
| `clicks` | Visitors' paths are for staff to read under Admin → Clicks; `analytics_summary` already gives an assistant the site's traffic. |
| `co_editing` | It shares typing between people's browsers; an assistant saves through the content tools. |
| `content_checks` | Its checks come back with every page an assistant writes (`checks`). |
| `events` | Events are a content type, so the content tools already read and write them; sign-ups are people's names and addresses, kept to the admin. |
| `exports` | It hands lists of personal data to a person's browser as files; an assistant reads the same lists through the modules' own tools. |
| `feature_flags` | Flags and experiments change what every visitor sees; staff switch them and keep versions in the admin. |
| `feedback` | Votes and comments come from visitors, and staff read them under Admin → Feedback. A poll is a block, which the content tools write like any other. |
| `feeds` | Serves feeds of content the content tools already reach. |
| `fonts` | One choice of fonts under Settings, which `settings_get` shows. |
| `image_providers` | Configured in the environment, not the admin. |
| `import` | Reads uploaded export files; `content_create` brings in content one item at a time. |
| `insights` | How the site is running is for staff and monitors to read; it holds no content or settings an assistant would change. |
| `magic_links` | Signing in. |
| `maps` | Places are a field of content types, so the content tools already read and write them (`{"lat": …, "lng": …}`); the map block is written like any block. Its tile and search settings are under Settings. |
| `mcp` | The connection itself. Its tokens are credentials. |
| `oauth` | It signs apps in, assistants included; its tokens are credentials an assistant never sees. |
| `og_images` | Drawn from each page automatically. |
| `passkeys` | Signing in. Passkeys are credentials; an assistant never adds or sees them. |
| `pdf` | PDFs are made from pages the content tools already reach. Templates are code that only staff with `pdf.manage` edit. |
| `qr_codes` | Codes are made for print in the page editor, and they lead to pages the content tools already reach. |
| `rate_limits` | Limits change who can reach the site; staff set them in the admin. |
| `response_cache` | The cache empties itself whenever the content tools change data; which routes it caches is staff's choice in the admin. |
| `routes` | Its language rules are set in the environment, and the content tools already make slugs and addresses by its rules. |
| `search` | The visitors' search; `content_list` searches for the assistant. |
| `seo` | The sitemap and structured data are made from the content the content tools already reach. |
| `sms` | Texts go to people's phones and cost money, so an assistant never sends or reads them. |
| `social_login` | Signing in. |
| `web_app` | No content or settings of its own. |
| `web_push` | Pushes reach people's browsers. Staff choose their own, and a post is pushed by itself when it goes live. |

Everything an assistant changes is in the audit log as its person's action, marked `"via": "AI assistant (<name>)"`.

## Security

- **OAuth 2.1** as the MCP authorization spec asks, from the `oauth` module ([Apps and sign-in](features/oauth.md)), which the mcp module requires:
  - discovery at `/.well-known/oauth-protected-resource` and `/.well-known/oauth-authorization-server`;
  - dynamic client registration at `/api/oauth/register` (public clients only, 60 an hour per address);
  - the authorization-code grant with PKCE (S256 only);
  - a `resource` check, and `iss` in the redirect;
  - revocation at `/api/oauth/revoke`.
- **Redirect addresses.** A redirect address must be `https`, `http` back to this computer (`localhost`, `127.0.0.1`, `[::1]`), or an app's own scheme. It may not have a fragment, and the redirect must match a registered address character for character. A sign-in with an unknown app or address shows an error and never redirects.
- **Tokens.** Codes work once, for 10 minutes. Access tokens last an hour. Refresh tokens last 30 days and work once: a reused one ends the whole connection. Both are claimed atomically, so two requests at the same moment can't both use one. Only SHA-256 hashes of tokens are stored, and `oauth:prune` (scheduled with `cms:prune`) deletes expired tokens and apps nobody connected.
- **One site.** A connection, and every token it holds, works only on the site it was made on.
- **When access ends.** Changing or resetting a password ends every connection, and so does deleting the account. Tokens stop working while their owner is suspended, or is staff who owes two-factor authentication (`REQUIRE_STAFF_2FA`).
- **Rate limits.** Each connection may make 120 requests a minute to `/api/mcp`. The per-address limits (600 a minute for `/api/mcp`, 120 for the token endpoint, 60 registrations an hour) are generous because hosted assistants call from shared addresses.

## Writing tools for a module

A module offers tools with the `tools()` hook. See [module-api.md](module-api.md#ai-tools).
