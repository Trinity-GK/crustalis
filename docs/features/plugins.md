# Plugins

The `plugins` module lets admins add features from **Admin → Plugins** without rebuilding the site, the way WordPress plugins are installed. A plugin is a signed package that adds:

- settings, filled in per site;
- permissions, granted in Admin → Roles;
- page blocks, written in page bodies as fences, like the core's `hero`;
- sidebar links;
- translations of its own labels;
- origins the site's pages may load images, frames, fonts or requests from.

A plugin runs no code. Everything it adds is data the CMS checks when it's uploaded, and its block templates can only fill in escaped values, so a plugin can't read data, change pages or break the site. Plugins with code, sandboxed in WebAssembly, are planned for 1.7 ([design](../plugins.md)). For anything a plugin can't do, write a [module](../modules.md).

## In the admin

**Install a plugin** (permission `plugins.install`)

1. Open **Admin → System → Plugins**.
2. Drop the `.cmsplugin` file on the upload box and press **Install**.
3. The plugin's page opens. Check **What it adds**: its permissions, settings, page blocks (with an example of each), sidebar links, the origins it lets pages load from, and its languages.

An installed plugin is off on every site. Uploading a package with the same id updates it. If the new version adds a permission, a sidebar link or an origin, it's switched off on every site until someone reviews it and switches it on again.

**Switch it on for a site** (permission `plugins.manage`)

1. On the plugin's page, press **Switch on for this site**. It applies to the site chosen in the site switcher.
2. Press **Settings** to fill in its settings for this site.
3. Write its block in a page body as a fence named after the block, with the lines from the example:

````markdown
```opening-notice
title: Closed on Monday
text: We're back on Tuesday at 9:00.
link: /contact
```
````

Switching a plugin on or off, or saving its settings, refreshes the site's cached pages. **Remove** (permission `plugins.install`) takes it off every site, with its settings. A switched-off plugin's fences show as code until it's switched on again.

Installing, updating, removing, switching and saving settings are recorded in the audit log.

## Trust

Only packages signed by a key the site trusts can be installed:

| Setting | Default | Effect |
| --- | --- | --- |
| `PLUGINS_ENABLED` | `true` | Serve Admin → Plugins and use the switched-on plugins |
| `PLUGINS_TRUSTED_KEYS` | | Base64 ed25519 public keys, comma-separated, whose signatures are accepted |
| `PLUGINS_ALLOW_UNSIGNED` | `false` | Accept unsigned packages, for writing plugins locally. Never in production |

A signature shows who published a package and that nothing in it changed since. It doesn't show the plugin is useful or harmless, so review what it adds before you switch it on. Every server, worker and site process picks up a change within 5 seconds.

## AI assistants

| Tool | Does |
| --- | --- |
| `plugins_list` | The installed plugins, whether each is on here, what it adds and its settings here |
| `plugins_switch` | Switches a plugin on or off for this site |
| `plugins_configure` | Saves a plugin's settings for this site, checked like the form |

All three need `plugins.manage`. Installing and removing stay in the admin, so a person reviews every package.

## Writing a plugin

A plugin is a folder:

```
opening-notice/
├── plugin.json
├── blocks/opening-notice.html
└── lang/ja.json
```

The [opening-notice example](../../modules/plugins/examples/opening-notice) is a complete one, packed and installed by the module's tests. Pack and sign it with:

```shell
cargo run -- plugins:keygen        # once: prints a public key for PLUGINS_TRUSTED_KEYS and a secret key
PLUGINS_SIGNING_KEY=<secret> cargo run -- plugins:pack modules/plugins/examples/opening-notice
```

`plugins:pack` checks the plugin as a site would, then writes `<id>-<version>.cmsplugin`. Without `PLUGINS_SIGNING_KEY` the package is unsigned, for sites with `PLUGINS_ALLOW_UNSIGNED=true`.

### plugin.json

| Key | |
| --- | --- |
| `id` | 2 to 40 lowercase letters, digits and `-`, starting with a letter. Its permissions and blocks are named after it. Ids of the CMS's modules and permission groups are refused |
| `name`, `version`, `cms` | The name (up to 80 characters), a semantic version, and the CMS versions it works with (`">=1.6, <2"`) |
| `description`, `author`, `homepage` | Shown in the admin; the homepage is an `https://` address |
| `permissions` | Up to 20 of `{ "key": "<id>.<what>", "label": "…" }` |
| `settings` | Up to 30 of `{ "key", "label", "help"?, "kind", "default"? }`. Kinds: `text` and `long_text` (with `max`), `toggle`, `number` (with `min` and `max`), `choice` (with `options`: `{ "value", "label" }`) |
| `blocks` | Up to 20 of `{ "kind", "label", "example"? }`. The kind is the id or `<id>-<what>`, and its template is `blocks/<kind>.html` |
| `nav` | Up to 10 sidebar links: `{ "label", "url", "icon"?, "permission"?, "under"? }`. The url is a path (`/…`) or an `https://` address, the icon an `i-lucide-…` name, and `under` is `settings` or `system` |
| `csp` | `{ "img": [], "frame": [], "font": [], "connect": [] }`, up to 20 origins in all, each `https://host`, `https://host:port` or `https://*.domain.tld` |

Unknown keys are refused, so a plugin written for a later CMS doesn't install half-working. A package holds only `plugin.json`, `blocks/*.html`, `lang/<locale>.json` and `signature.json`, up to 2 MB in all and 256 KB per file.

### Block templates

A template is HTML with three kinds of tag:

| Tag | Becomes |
| --- | --- |
| `{{ title }}` | The fence's `title:` line, escaped; empty if there's none |
| `{{ settings.signature }}` | The plugin's setting on this site, escaped (a toggle is `1` or `0`) |
| `{{#text}}…{{/text}}`, `{{^text}}…{{/text}}` | Kept only when the value is set (or, with `^`, not set). A toggle that's off and empty text count as not set |

There are no loops, no raw output and no includes. The page sanitizer then cleans the result like the rest of the body: scripts, event handlers, styles and unknown classes are dropped. To style a block, use the core blocks' classes, such as `cms-block`, `cms-cta`, `cms-block-title`, `cms-block-text` and `cms-button`.

### Translations

`lang/<locale>.json` maps the plugin's English labels to that language: its permission, setting, block and link labels. Text authors write in a fence is already in the page's language.

## For developers

The module plugs into kernel hooks that answer while the application runs, rather than from `'static` lists: `permissions_now`, `block_now`, `translations_now`, `translate_now` and `csp_now`. Each application keeps its own copy of the plugins (`Module::configure`), loads it when it boots (`Module::booted`) and reloads it every 5 seconds, so a change made on the admin service reaches the site service ([registry.rs](../../modules/plugins/src/registry.rs)). Packages are read and checked in [package.rs](../../modules/plugins/src/package.rs), and templates filled in by [template.rs](../../modules/plugins/src/template.rs).

## Limits

- No code: no requests, no data, no events or schedules. Those come with WebAssembly plugins in 1.7.
- No page fields, admin screens, `<head>` tags or routes.
- Templates can't use the core block's classes for other elements than theirs, or add classes of their own.
- Each site that wants a plugin switches it on separately.
