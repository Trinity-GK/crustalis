# Plugins

The `plugins` module lets admins add features from **Admin → System → Plugins** without rebuilding the site, the way WordPress plugins are installed. A plugin is a signed package that adds:

- settings, filled in per site;
- permissions, granted in Admin → Roles;
- page blocks, written in page bodies as fences, like the core's `hero`;
- sidebar links;
- translations of its own labels;
- origins the site's pages may load images, frames, fonts or requests from;
- optionally, code: blocks that compute their HTML, checks on drafts before they're published, pages under `/plugins/<id>/`, admin screens, overview cards, sections under pages, AI tools, hourly or daily runs, answers to events (a form sent, a comment, a newsletter sign-up), template email and work run later.

Without code, everything a plugin adds is data the CMS checks when it's uploaded, and its block templates can only fill in escaped values. A plugin's code is a WebAssembly component that runs in a sandbox: no files, network, database or clock of its own, a time and memory limit on every call, and only what the admin approved on top (see [Plugins with code](#plugins-with-code)). For anything a plugin can't do, write a [module](../modules.md).

## In the admin

**Install a plugin** (permission `plugins.install`)

1. Open **Admin → System → Plugins**.
2. Drop the `.cmsplugin` file on the upload box and press **Install**.
3. The plugin's page opens. Check **What it adds**: its permissions, settings, page blocks (with an example of each), sidebar links, the origins it lets pages load from, and its languages. A plugin with code also shows **What its code does**: what it may use (its own data, published content, requests to named hosts), and where it runs (blocks, checks, its pages, schedules and AI tools).

An installed plugin is off on every site. Uploading a package with the same id updates it, when its version is newer than the installed one and, for a signed plugin, it's signed by the same key: an older version or another signer (or none) is refused, so remove the plugin first to change who signs it. If the new version adds a permission, a sidebar link or changes a link's permission, an origin (or moves one to another kind, such as from images to frames), or anything its code may use or do, it's switched off on every site until someone reviews it and switches it on again. Installing, updating and removing a plugin need `plugins.install` on every site, since a plugin is installed for all of them.

**Switch it on for a site** (permission `plugins.manage`)

1. On the plugin's page, read what it adds and what its code may do, then press **Switch on for this site** at the end. It applies to the site chosen in the site switcher.
2. Press **Open its settings** in the notice that follows to fill in its settings for this site. Its settings page says when it's still off here.

The list says **On for this site** or **Installed, off on this site**, and links to an enabled plugin's own screens.
3. Write its block in a page body as a fence named after the block, with the lines from the example:

````markdown
```opening-notice
title: Closed on Monday
text: We're back on Tuesday at 9:00.
link: /contact
```
````

Switching a plugin on or off, or saving its settings, refreshes the site's cached pages. **Remove** (permission `plugins.install`) asks first, then takes it off every site, with its settings and the data it kept. A switched-off plugin's fences show as code until it's switched on again.

Installing, updating, removing, switching and saving settings are recorded in the audit log.

## Trust

Only packages signed by a key the site trusts can be installed:

| Setting | Default | Effect |
| --- | --- | --- |
| `PLUGINS_ENABLED` | `true` | Serve Admin → System → Plugins and use the switched-on plugins |
| `PLUGINS_TRUSTED_KEYS` | | Base64 ed25519 public keys, comma-separated, whose signatures are accepted |
| `PLUGINS_ALLOW_UNSIGNED` | `false` | Accept unsigned packages, for writing plugins locally. Never in production |

A signature shows who published a package and that nothing in it changed since. It doesn't show the plugin is useful or harmless, so review what it adds before you switch it on. Every server, worker and site process picks up a change within 5 seconds.

## AI assistants

| Tool | Does |
| --- | --- |
| `plugins_list` | The installed plugins, whether each is on here, what it adds and its settings here |
| `plugins_switch` | Switches a plugin on or off for this site |
| `plugins_configure` | Saves a plugin's settings for this site, checked like the form |
| `plugins_call` | Runs one of the AI tools a plugin's code offers, on this site |

The first three need `plugins.manage`; `plugins_call` needs the permission the plugin's tool names, if any. Installing and removing stay in the admin, so a person reviews every package.

## Writing a plugin

Start one with `npm run make:plugin -- <id>`: it writes `plugins/<id>/` (or `--dir`) with `plugin.json`, a setting, a block, Rust code with an admin screen, records and a daily run, and a README on building, packing and signing. It packs as it is, and it's its own project, so it can move to its own repository; outside this checkout its `Cargo.toml` takes the SDK from this CMS version's tag. `--no-code` writes a block template instead of code.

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
| `name`, `version`, `cms` | The name (up to 80 characters), a semantic version, and the versions of the plugin API it works with (`">=1.6, <2"`). The plugin API is numbered apart from the CMS since 2.0, which didn't change it: CMS 2.0 offers plugin API 1.10, and its version goes up when a release adds to what plugins can do (`PLUGIN_API` in [package.rs](../../modules/plugins/src/package.rs)). |
| `description`, `author`, `homepage` | Shown in the admin; the homepage is an `https://` address |
| `permissions` | Up to 20 of `{ "key": "<id>.<what>", "label": "…" }` |
| `settings` | Up to 30 of `{ "key", "label", "help"?, "kind", "default"? }`. Kinds: `text` and `long_text` (with `max`), `toggle`, `number` (with `min` and `max`), `choice` (with `options`: `{ "value", "label" }`) |
| `page_fields` | Up to 30 fields on every page of the sites it's on, declared like `settings`. See [Page fields](#page-fields) |
| `blocks` | Up to 20 of `{ "kind", "label", "example"? }`. The kind is the id or `<id>-<what>`, and its template is `blocks/<kind>.html`. In the admin's visual editor the block gets a form with a text field for each `key:` line of its example |
| `nav` | Up to 10 sidebar links: `{ "label", "url", "icon"?, "permission"?, "under"? }`. The url is a path (`/…`) or an `https://` address, the icon one of the [content type icons](../../modules/pages/src/support/content_model.rs) (bundled with the admin, so nothing is fetched while it runs), and `under` is `settings` or `system` |
| `csp` | `{ "img": [], "frame": [], "font": [], "connect": [] }`, up to 20 origins in all, each `https://host`, `https://host:port` or `https://*.domain.tld` (a wildcard never covers a shared suffix, such as `*.co.uk` or `*.github.io`, where each subdomain is someone else's) |
| `code` | What its `plugin.wasm` does and may use; see [Plugins with code](#plugins-with-code) |

Unknown keys are refused, so a plugin written for a later CMS doesn't install half-working. A package holds only `plugin.json`, `blocks/*.html`, `lang/<locale>.json`, `plugin.wasm` and `signature.json`, up to 5 MB in all, 256 KB per file and 8 MB for `plugin.wasm` unpacked.

### Page fields

A plugin's page fields show in a section of the page form under the plugin's name, on each site it's switched on, and work like a module's ([page fields](../modules.md#page-fields)): the save checks every value (errors are keyed `fields.<id>.<key>`), the site's page gets them as `fields.<id>`, and approvals and revisions carry them. While a plugin is off, its saved values stay and come back when it's on again. Plugin code gets the values of its own fields, with defaults for those never saved, as JSON in each page's `plugin_fields`. The countdown example adds a toggle, and its page section shows only where an editor ticked it:

```json
"page_fields": [{ "key": "next_date", "label": "Show the next date under this page", "kind": "toggle" }]
```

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

## Plugins with code

A plugin's code is written against the interface `cms:plugin@1.1.0` ([plugin.wit](../../modules/plugins/wit/plugin.wit)). The CMS keeps it working in every 1.x release: later versions only add to it, so a plugin built for `cms:plugin@1.0.0` (CMS 1.7) installs and runs unchanged. 1.1.0 (CMS 1.8) adds [sending email](#sending-email) and [running later](#running-later). In Rust, the [`cms-plugin` SDK](../../modules/plugins/sdk/src/lib.rs) does the wiring, and the [countdown example](../../modules/plugins/examples/countdown) uses every part of it:

```rust
use cms_plugin::{Plugin, Request, Response, escape, setting};

struct Countdown;

impl Plugin for Countdown {
    fn render_block(_kind: &str, source: &str) -> Option<String> {
        let suffix: String = setting("suffix")?;
        Some(format!("<p class=\"cms-block-text\">{} {suffix}</p>", escape(source.trim())))
    }

    fn handle_request(request: Request) -> Response {
        Response::json(200, &cms_plugin::serde_json::json!({ "path": request.path }))
    }
}

cms_plugin::export!(Countdown);
```

Build and pack it:

```shell
rustup target add wasm32-unknown-unknown     # once
cd modules/plugins/examples/countdown && cargo build --release --target wasm32-unknown-unknown
cargo run -- plugins:pack modules/plugins/examples/countdown --code modules/plugins/examples/countdown/target/wasm32-unknown-unknown/release/countdown.wasm
```

`plugins:pack` turns the compiled module into a component, checks it fits the interface, and adds it to the package as `plugin.wasm`. Other languages work too, as long as they build a component of `cms:plugin@1.x` with no other imports.

### What code can do

Each part runs only if `plugin.json`'s `code` says so:

| `code` key | The plugin's code |
| --- | --- |
| (a block with no template) | `render-block` returns the block's HTML. The page sanitizer cleans it like a template's |
| `"checks": true` | `content-checks` returns problems for the editor's Checks panel; an error stops publishing. Rule names are prefixed with the plugin's id, and messages are translated through its `lang/` files |
| `"routes": true` | `handle-request` answers `GET /plugins/<id>`, `GET /plugins/<id>/…` and `POST /plugins/<id>/…` (with the site's CSRF check) with JSON, plain text or CSV |
| `"tools": [...]` | `call-tool` answers the AI tools it lists: `{ "name", "description", "input"?, "permission"? }`, called through `plugins_call` |
| `"schedule": ["hourly", "daily"]` | `on-schedule` runs at those times for each site it's on, on one server (`plugins:schedule hourly`) |
| `"screens": [...]` | `admin-screen` draws its [admin screens](#admin-screens): `{ "path", "label", "icon"?, "under"?, "permission"? }`, each a sidebar link |
| `"events": [...]` | `on-event` hears [events](#events) from the queue: about pages and campaigns (with the `content` capability) or about people (with `people`) |
| `"mail": { "to": [...] }` | Whom it may [email](#sending-email): `user`, `staff`, `person`, `setting`, `audience`, and `address` with `mail-anyone`. Needs the `mail` capability |
| `"dashboard": { "permission"? }` | `dashboard-card` returns a card for the admin's overview, or none |
| `"section": true` | `page-section` returns HTML to show under a live page on the site, or none. See [page sections](#page-sections) |

And what it may use, each a `capabilities` entry the admin approves:

| Capability | Gives |
| --- | --- |
| (always) | Logging, the current site, the time, its own settings, and on admin screens, cards and AI tools the staff member using them |
| `records` | Its own data on each site: text values by collection and key, up to 64 KB each and 100,000 in all, site-wide or [about one person](#records-about-people). Removing the plugin deletes them |
| `content` | Reading the site's published pages, posts and entries, and hearing their events |
| `people` | Hearing [events about people](#events-about-people): comments, messages, forms, sign-ups and newsletter subscriptions, with names and answers, each person a token |
| `http` | HTTPS requests to the `hosts` it lists, such as `api.example.com`, never to this server or a private network; responses up to 1 MB |
| `write` | [Writing drafts](#writing-content) as the staff member using it, by their role's rules. It never publishes |
| `mail` | [Sending template email](#sending-email) to the kinds of recipient it declares, within its limits |
| `mail-anyone` | Email to any address it chooses, transactional templates only, with lower limits. The approval screen shows it in red |
| `defer` | [Running again later](#running-later), up to 30 days ahead |

While a block renders or a check runs, only the first row is available, so pages never wait on a plugin's requests.

### Events

A plugin hears the events it lists, one queued call each, after the change is saved and on the page's site, so a slow or failing plugin never holds up an editor. `data` is JSON:

```json
{ "id": 12, "kind": "post", "slug": "launch", "title": "Launch", "status": "published", "live": true }
```

`page.went_live` comes when a page is published now or its scheduled time arrives; `page.updated` on every save, drafts included. An event isn't retried: a failure is logged like any other call. Read the page itself with `content::find` when it's live.

| Event | When | `data` | Capability |
| --- | --- | --- | --- |
| `page.created`, `page.updated`, `page.deleted`, `page.went_live` | A page, post or entry changes | As above | `content` |
| `newsletter.campaign_sent` | A newsletter campaign finishes sending | `id`, `subject`, `recipients`, `sent`, `failed`, `suppressed` | `content` |
| `comment.created`, `comment.approved` | Someone comments (not spam), or a comment goes live | `id`, `page_id`, `page_title`, `page_url`, `name`, `locale`, `author` | `people` |
| `contact.received` | Someone writes in through the contact form | `id`, `name`, `locale`, `sender` | `people` |
| `form.submitted` | Someone sends a form | `form` (its slug), `id`, `answers` (`key`, `label`, `value`; email answers left out), `locale`, `sender` if it asked for an email | `people` |
| `user.registered`, `user.verified` | Someone signs up, or confirms their email address | `name`, `locale`, `user` | `people` |
| `newsletter.confirmed`, `newsletter.unsubscribed` | A subscription is confirmed (by link, or by an account that opted in), or ended | `id`, `locale`, `tags`, `subscriber` | `people` |

#### Events about people

The fields `author`, `sender`, `user` and `subscriber` are **person tokens**, such as `"p_3f9c…"`: never an address or an account id. A token is tied to the plugin and the site and lasts 30 days, so a plugin can name the person back to the CMS (to [email](#sending-email) someone who wrote in) without learning who they are or being able to write to an address of its choosing. Tokens are dropped when the person's account is deleted and when the plugin is removed, and the expired ones every night.

Modules announce these with the kernel's `Announced` event (`cms_kernel::events::announce(name, data, people)`), which works with or without the plugins module; to add an event, announce it and list it in [package.rs](../../modules/plugins/src/package.rs)'s `EVENTS` with its capability.

### Page sections

With `"section": true`, the plugin's `page-section` gets each live page (its kind, slug, title, address, body and fields) as it's viewed, and may return HTML to show under the body, as the comments module shows its thread. The CMS cleans it with the page body's allowlist, so scripts, event handlers and styles are dropped, and shows it in a `<section class="cms-plugin-section" data-plugin="<id>">`. The countdown example shows the next date under the pages whose [page field](#page-fields) asks for it:

```rust
fn page_section(page: Page) -> Option<String> {
    let fields: Value = serde_json::from_str(&page.plugin_fields).ok()?;
    if fields["next_date"] != true {
        return None;
    }
    let (title, _, days) = dates().into_iter().find(|(_, _, days)| *days >= 0)?;
    Some(format!("<p>Coming up: <strong>{}</strong>, in {days} days.</p>", escape(&title)))
}
```

It runs on every view, after the page cache, with an overview card's budget (about 200 million instructions and 2 seconds), so it may read records and content but should stay quick. It doesn't know who is looking, and never runs for a shared preview link. A failing or slow section is left off and logged; the page still renders.

### Records about people

Anything a plugin keeps about a person goes in `user_records`, by their user id, rather than `records`: the CMS lists those records in the person's data export (Settings → Your data, under `plugins`) and deletes them with their account, so a plugin never has to handle either. The user must exist. The countdown example notes who added each date:

```rust
use cms_plugin::{current_user, records, user_records};

records::put("dates", "launch", r#"{"title":"Launch","date":"2027-03-01"}"#)?;
if let Some(user) = current_user() {
    user_records::put(user.id, "added", "launch", "Launch")?;
    let yours = user_records::list(user.id, "added", None, 100)?.len();
}
```

They take the same collections, keys, sizes and listing as `records`, and live apart from them: `records::get("added", "launch")` doesn't see the one above.

### Admin screens

A plugin's screens live at `/admin/plugins/<id>/screens…`, behind the admin's sign-in and the screen's `permission`. Its code never sends HTML or script to the admin: it describes the screen as JSON and the admin draws it with its own components, showing everything as text. With the SDK:

```rust
use cms_plugin::ui::{Button, Field, Screen};
use cms_plugin::{AdminAnswer, Request};

fn admin_screen(request: Request) -> AdminAnswer {
    match (request.method.as_str(), request.path.as_str()) {
        ("POST", "/add") => AdminAnswer::redirect("", Some("Date added.")),
        _ => AdminAnswer::screen(
            &Screen::new("Countdowns")
                .table(&["Title", "Date"], vec![vec!["Launch".into(), "2027-03-01".into()]], "No dates yet.")
                .form("/add", "Add date", vec![Field::text("title", "Title").required(), Field::date("date", "Date")])
                .buttons(vec![Button::post("Remove all", "/clear").confirm("Remove every date?").color("error")]),
        ),
    }
}
```

| Section | Shows |
| --- | --- |
| `{ "type": "text", "text" }` | A paragraph |
| `{ "type": "stats", "items": [{ "label", "value" }] }` | Figures side by side, up to 12 |
| `{ "type": "table", "columns", "rows", "empty"? }` | Rows of text, up to 12 columns and 500 rows |
| `{ "type": "form", "action", "submit", "fields" }` | Fields of kind `text`, `long_text`, `number`, `toggle`, `choice` (with `options`), `date` or `datetime` (`2027-03-01T09:30`) |
| `{ "type": "link", "label", "href", "text"? }` | A link to another admin page, such as an email template: `href` is a path under `/admin/` |
| `{ "type": "actions", "items": [{ "label", "action", "method"?, "confirm"?, "color"? }] }` | Buttons that post, or open another screen with `"method": "get"` |

A form posts its values as a JSON object to its `action`, a path within the plugin's screens such as `/add`; a button posts with an empty body. The plugin answers a post with `redirect` (another screen and an optional message) or `invalid` (a message under each field it didn't accept). Anything else, or a screen the admin can't draw, shows an error instead. A card is a screen without forms; it links to the plugin's first screen when the person may open it.

### Writing content

With the `write` capability, code can create drafts and change pages, posts and entries, through the same rules as the editor:

```rust
use cms_plugin::{PageDraft, Saved, content};

let draft = PageDraft {
    kind: "page".into(),
    title: "Countdown: Launch".into(),
    slug: "countdown-launch".into(),
    excerpt: None,
    body: "```countdown\ntitle: Launch\ndate: 2027-03-01\n```".into(),
    fields: None, // or a JSON object of field values
    tags: None,   // or the tags to set
};
let id = content::create_draft(&draft)?;
match content::update_draft(id, &draft)? {
    Saved::Saved => {}              // the draft is saved
    Saved::WaitingForApproval => {} // the page is live: a publisher approves the change
}
```

- **Only while someone acts through it**: when they send a form or press a button on its admin screens, or through its AI tools. The plugin writes as that person: their role must allow creating or editing the type, the item is theirs as author, and the editor's checks, slug rules, field rules and editing locks all apply. Showing a screen, a card, a route, an event or the schedule can't write.
- **It never publishes.** A new item is a draft, and the status of an existing one doesn't change. Changes to a live page wait for a publisher's [approval](approvals.md), even when the person could publish them, so someone always looks before a plugin's words go live. Live posts and entries, which have no approvals, can only be changed in the editor.
- Every change keeps a revision like the editor's, and the audit log records it twice: the editor's entry, by the person, and a `plugin.wrote` entry naming the plugin.

The countdown example drafts a page for each of its dates from a button on its screen; pressing it again saves the same draft, or sends the change for approval once the page is live.

### Sending email

With the `mail` capability, code sends template emails through the site's [email module](email.md), the same path as every other email: the suppression list applies, every send is in the send log under `plugin:<id>`, and marketing email gets its unsubscribe link and headers. The plugin names a template by key and **whom** it goes to, never an address, from the kinds it declares in `"mail": { "to": [...] }`:

| Recipient | Who |
| --- | --- |
| `user` | A user, by id |
| `staff` | Every staff member who holds a permission, such as `admin.access` |
| `person` | Someone an [event](#events-about-people) was about, by its person token: to answer someone who wrote in |
| `setting` | The address in one of the plugin's settings, as an admin typed it |
| `audience` | An audience from `mail::audiences()`, such as `newsletter`, `newsletter:ja` or a saved audience (`newsletter:audience:<id>`): the newsletter's confirmed subscribers, each in their language |
| `address` | Any address, with the `mail-anyone` capability only |

```rust
use cms_plugin::{Recipient, mail};

// From a `contact.received` event.
mail::send(Recipient::Person(sender), "contact-thanks", &json!({ "name": name }))
    .locale(&locale)
    .once("thanks")
    .go()?;
```

- **The template decides the kind.** A marketing template goes only to an audience, and a transactional one never does. The account emails (`core.*`) can't be sent.
- **Limits**, per plugin and site: 200 emails an hour and 1,000 a day by default (50 and 200 with `mail-anyone`), and no one gets more than 5 a day from one plugin. An audience counts each subscriber. Admins change the limits on the plugin's page, which also shows what it sent and had refused in the last day.
- **`once`**: sends with the same key reach each recipient once within 30 days.
- **Not everywhere**: in events, schedules, AI tools and an admin screen's forms and buttons, but not while a block renders or a check runs, not in the plugin's pages or page sections, which anyone can call, and not while a screen or overview card is only shown, which a link from another site can make a staff member's browser do. The same goes for `defer`.
- Over a limit, to a kind it didn't declare, or with the wrong kind of template, `go()` returns an error and the refusal is logged. `mail::templates()` lists the site's templates by key and name.

The countdown example emails staff with the `message` template on the day a date comes. The [auto-email example](#automated-email) is a whole plugin built on sending email and running later.

### Automated email

[modules/plugins/examples/auto-email](../../modules/plugins/examples/auto-email) sends one of the site's email templates when something happens, now or later. Under **Admin → Automated email**, a rule is:

- **When:** someone writes in through the contact form, sends a form, has a comment approved, signs up or confirms their address, or confirms their newsletter subscription, or a page, post or entry goes live.
- **Only for:** the kind of page (such as `post`) or the form (such as `quote`), or empty for all.
- **To:** the person it's about, staff, newsletter subscribers in its language, or a newsletter audience. For staff, **Staff permission** narrows it to those who hold one permission, such as `forms.manage`; empty sends to all staff.
- **Template:** one of the site's templates (Admin → Email). Marketing templates go only to subscribers.
- **Wait:** at once, or up to 30 days in minutes, hours or days. A rule switched off or deleted while a send waits sends nothing.

| Rule | When | Only for | To | Template | Wait |
| --- | --- | --- | --- | --- | --- |
| Thank-you | Someone writes in | | The person it's about | `message` | At once |
| New post | A page goes live | `post` | Subscribers in its language | `newsletter` | 30 min |

The template gets the event's data, plus `heading` (the rule's name), `text`, `content`, `url` and `button`; for a page, its `title` and `url`. Each rule reaches each recipient once per item (a post that goes live twice is announced once), and the suppression list and the plugin's limits apply as to any plugin's email. The overview card counts the rules switched on and the emails sent. It keeps nothing about people: their tokens wait only in its calls put off.

Build and pack it like the countdown (`auto_email.wasm`), with `PLUGINS_SIGNING_KEY` set to sign it for sites that only take signed plugins.

### Running later

With the `defer` capability, `cms_plugin::defer(seconds, name, &data)` calls the plugin's `on_event` again after `seconds` (at most 30 days) with the name `later.<name>` and `data`, on the same site. That's how a plugin waits an hour before a welcome email. The calls wait in the database (`plugin_deferred`), so they survive restarts, and `plugins:deferred` runs those that are due every minute, each once. At most 10,000 wait per plugin and site. Switching the plugin off on a site drops its calls there, removing it drops them all, and a call whose data holds a person token is in that person's data export and is deleted with their account.

### Limits on code

- Each call runs in a fresh instance with up to 64 MB of memory and a fuel budget: a block or check about 50 million instructions (and 1 second), an overview card or page section 200 million (2 seconds), a page, admin screen, event or AI tool 2 billion (5 seconds), a scheduled run 10 billion (60 seconds).
- A call that fails, traps or runs out is logged; a block renders nothing, a check finds nothing, a page answers `503` and the page around it still renders.
- A plugin's pages get the method, path, query, body and the `accept`, `accept-language`, `content-type`, `if-none-match` and `user-agent` headers: never cookies, sessions or credentials. HTML responses are refused (`502`), so a plugin's page can't run script on the site's origin.
- Blocks are part of the cached page, so a block that shows the time (like the countdown) is as fresh as the page cache.

## For developers

The module plugs into kernel hooks that answer while the application runs, rather than from `'static` lists: `permissions_now`, `block_now`, `is_block_now`, `translations_now`, `translate_now` and `csp_now`, plus `content_checks`, its routes and a schedule. Each application keeps its own copy of the plugins (`Module::configure`), loads it when it boots (`Module::booted`) and reloads it every 5 seconds, so a change made on the admin service reaches the site service ([registry.rs](../../modules/plugins/src/registry.rs)). Packages are read and checked in [package.rs](../../modules/plugins/src/package.rs), templates filled in by [template.rs](../../modules/plugins/src/template.rs), and code run by [runtime.rs](../../modules/plugins/src/runtime.rs) in Wasmtime, compiled once per package and kept apart from the plugin list (table `plugin_codes`) so reloading never reads it. Email goes out through the kernel's `support::template_mail`, which the email and newsletter modules answer, so the plugins module doesn't depend on either ([mail.rs](../../modules/plugins/src/mail.rs), [deferred.rs](../../modules/plugins/src/deferred.rs)). The tests build the example and [a plugin that misbehaves on purpose](../../modules/plugins/tests/greedy/src/lib.rs) to WebAssembly, so they need the `wasm32-unknown-unknown` target; a copy of it built for `cms:plugin@1.0.0` ([fixtures](../../modules/plugins/tests/fixtures)) shows older plugins still run.

## Limits

- No `<head>` tags, top-level routes, middleware, SQL or migrations, by design ([design](../plugins.md)).
- Templates can't use the core block's classes for other elements than theirs, or add classes of their own.
- Each site that wants a plugin switches it on separately.
