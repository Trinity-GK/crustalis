# Installable web app

The `web_app` module makes the public site installable: browsers offer **Install** from their menu, and phones **Add to Home Screen**. It adds a web app manifest, app icons drawn from the site name, and a service worker that shows an offline page when a page can't load.

## In the admin

There is no screen of its own. The app takes its details from **Admin → Settings**:

- **Site name** is the app's name (its first 12 characters are the short name under the icon).
- **Tagline** is its description.
- The icon is the site name's first letter on the brand colours.

Change them there and save; the manifest and icons follow on the next request.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `WEB_APP_ENABLED` | `true` | Offer the site as an installable app. `false` leaves a plain website: no manifest, icons, worker or offline page |
| `APP_LOCALE` | `en` | The manifest's language |

No permission. Remove the module with `npm run module:remove web_app`. It has no tables.

## For developers

What the module serves on the site:

| Address | What |
| --- | --- |
| `/manifest.webmanifest` | Name, short name, description, language, `start_url: "/"`, `display: "standalone"`, icons |
| `/icons/app-180.png`, `/icons/app-192.png`, `/icons/app-512.png` | The icons; no other sizes exist |
| `/sw.js` | The service worker ([sw.js](../../modules/web_app/src/sw.js)) |
| `/offline` | The page shown when the network fails; it has no scripts |

The manifest link, theme colour and touch icon reach every site page through the `head` hook, the reference example of that hook:

```rust
fn head(&self, bundle: Bundle) -> &'static str {
    match bundle {
        Bundle::Site => concat!(
            r#"<link rel="manifest" href="/manifest.webmanifest">"#,
            r##"<meta name="theme-color" content="#0f172a">"##,
            r#"<link rel="apple-touch-icon" href="/icons/app-180.png">"#,
        ),
        Bundle::Admin => "",
    }
}
```

The site registers the worker only in a production build, and only when the manifest link is on the page ([resources/js/site/app.ts](../../resources/js/site/app.ts)). So `npm run dev` never meets a stale worker; test it with `npm run build`.

To change the icon's drawing, edit `app_icon` in [modules/og_images/src/cards.rs](../../modules/og_images/src/cards.rs) (the web_app module requires og_images). To make browsers drop everything an older worker stored, bump `VERSION` in `sw.js`:

```js
const VERSION = 'v2';
```

The module has no AI assistant tools.

## Limits and gotchas

- The worker fetches every page from the network. It stores only the offline page and hashed build files, never pages, so nothing a signed-in visitor saw stays on the device. The site doesn't work offline beyond that page.
- The theme colour (`#0f172a`) is fixed in the module's code, not a setting.
- Only the public site is installable; the admin has no manifest.

## See also

- [Content → Installing the site](../content.md#installing-the-site), PWA rules in [Business rules](../business-rules.md#installable-site)
- [modules/web_app/src/handlers.rs](../../modules/web_app/src/handlers.rs), [modules/web_app/src/lib.rs](../../modules/web_app/src/lib.rs)
