# Site settings

Site settings are what staff change without a deploy: the site's name, tagline, contact address, footer text, and whether the content checks may block publishing. Modules add settings of their own on separate screens. Settings are stored in the database, per site, and take effect on the next request.

## In the admin

**Change the site's settings**

1. Open **Admin → Settings**.
2. Edit any of:
   - **Site name**: used in every page title (`Page · Site name`) and the app manifest.
   - **Tagline**: "Shown on the home page", and the fallback description for pages without one.
   - **Contact email**: where [contact form](contact.md) messages are emailed.
   - **Footer text**.
   - **Block publishing while the checks find errors**: when on, the server refuses to publish content whose [checks](approvals.md) find errors. When off, the editor only asks first.
3. Press **Save settings**.

**Module settings.** Under **Module settings**, a button per installed module that has settings (Analytics, Comments, Fonts, …) opens `/admin/settings/modules/{module}`, titled **Settings: :name**. Change the values and press **Save settings**. **Fonts** (the fonts module) has the **Body font** and **Heading font**: the families built into the site, or **System font**; the heading font can also be **Same as body text**.

## Settings

The site settings are database values, not environment variables. Permission: **Change site settings** (`settings.manage`). The fonts on offer come from `vite.config.ts` ([Frontend → Fonts](../frontend.md#fonts)).

## For developers

**Read the site's settings** with `support::settings::current()`. It returns the current site's `SiteSettings`, with defaults for anything never saved:

```rust
use cms_kernel::support::settings;

let site = settings::current().await?;
let title = format!("Contact · {}", site.site_name);
if !site.contact_email.is_empty() {
    // send it there
}
```

Fields: `site_name`, `tagline`, `contact_email`, `footer_text`, `block_publishing_with_errors`. The fonts are the fonts module's settings (`settings::of("fonts")`, keys `body` and `heading`). Handlers rarely need the name themselves: `seo::describe` builds the title from it ([SEO and sitemaps](seo.md)).

**Give a module settings.** Declare them in the module and return them from `settings()`. The core draws the form, checks each value when it's saved, and lists the module under **Module settings** (from the examples module):

```rust
use cms_kernel::modules::Setting;

const SETTINGS: &[Setting] = &[
    Setting::long_text("intro", "Introduction").help("Shown at the top of the public examples page."),
    Setting::number("recent_pages", "Recent pages to list", 1, 10, "3"),
];

impl Module for Examples {
    fn settings(&self) -> &'static [Setting] {
        SETTINGS
    }
}
```

Kinds: `Setting::text`, `long_text`, `toggle`, `number(key, label, min, max, default)` `choice(key, label, &[(value, label)])` `choice_from(key, label, options, default)` and `secret(key, label)` (stored encrypted, never sent back to the browser, read with `.secret(key)`), where `options` is a `fn() -> Vec<(String, String)>` asked each time the form is drawn or saved (labels as shown, so translate them there), with `.default(…)` and `.help(…)`. Read them with `settings::of`, which takes a `String`:

```rust
let settings = cms_kernel::modules::settings::of("examples".to_owned()).await?;
let intro = settings.text("intro");
let count = settings.number("recent_pages");
```

In tests, `app::testing::set_module_setting("examples", "intro", "Hi").await?` stores a value as if staff had saved it.

## Limits and gotchas

- Module text settings take up to 255 characters, long text 5,000; numbers must be in range and choices from the list. A saved value that no longer fits (a narrowed range) falls back to the default.
- Labels and help text are translated: add them to the module's `lang/<locale>/server.json`.
- A module choice whose list comes from the build or the database (`Setting::choice_from`, like the fonts) always accepts its default, so the form saves before the list has anything in it. A stored font that's no longer built reads as the default.
- Changing settings is recorded in the [audit log](audit-log.md).
- Settings are per site in a [multi-site](multi-site.md) installation.

## See also

- [Content → Site settings](../content.md#site-settings), [Modules → Settings](../modules.md#settings), the SET and FONT rules in [Business rules](../business-rules.md#fonts)
- [src/support/settings.rs](../../src/support/settings.rs), [src/modules/settings.rs](../../src/modules/settings.rs), [modules/admin/src/settings.rs](../../modules/admin/src/settings.rs), [modules/admin/resources/js/admin/pages/admin/Settings.vue](../../modules/admin/resources/js/admin/pages/admin/Settings.vue)
