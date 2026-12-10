# Third-party scripts

Third-party scripts are analytics or marketing scripts from other services, added by address. While at least one is active, the site shows a consent banner, and each script loads only for visitors who agree to its category. Nothing loads before they choose. With no active scripts there is no banner and no optional cookie.

For page views counted on the server, without scripts or a banner, see [Analytics](analytics.md).

## In the admin

**Add a script**

1. Open **Admin → Scripts** and press **New script**. Saving, changing and removing a script ask for your password if you haven't confirmed it recently ([Sudo mode](sudo-mode.md)).
2. Fill in **Name** ("Shown to visitors in the consent banner.") and **Script address**, such as `https://stats.example.com/script.js`.
3. Pick a **Category**: **Analytics** or **Marketing**.
4. Under **Also sends data to**, list the other `https` origins the script reports to, one per line. Its own origin is allowed already.
5. Leave **Active** ticked and press **Save**.

A script that isn't active shows as **Paused** in the list and isn't offered. The bin removes it.

**What visitors see.** The banner offers the active scripts by category. Refusing, or never answering, loads nothing. The choice is kept in the `cms_consent` cookie. The banner asks again whenever the list of scripts changes, and **Privacy choices** in the footer reopens it. Withdrawing consent reloads the page so loaded scripts stop.

## Settings

No environment settings. Permission: **Change site settings** (`settings.manage`), plus a recent password confirmation for changes.

## For developers

The shared `consent` prop carries the active scripts and the list's version, or `null` when there are none. The site's [ConsentBanner.vue](../../resources/js/site/components/ConsentBanner.vue) loads the scripts once a visitor agrees. Each choice is posted to `/consent` and recorded with a random visitor ID, the categories and the list's version, never an account or address.

The content security policy lets in images and requests to the active scripts' origins and the origins they report to ([Content security policy](csp.md)). Scripts themselves are trusted through the nonce and `'strict-dynamic'`.

A test with a script in place (from [tests/consent.rs](../../tests/consent.rs)):

```rust
use app::models::ThirdPartyScript;
use laravel::model::create;

#[laravel::test]
async fn active_scripts_are_offered_to_visitors(app: Application) -> laravel::Result<()> {
    ThirdPartyScript::factory().create().await?;

    app.get("/")
        .await
        .assert_inertia()
        .has("consent.version")
        .equals("consent.scripts.0.category", "analytics");

    Ok(())
}
```

## Limits and gotchas

- Script addresses must be public `https://` addresses: no `localhost`, private or internal hosts. "Also sends data to" takes bare `https://` origins on public hosts.
- A script runs with the page's full access. Add only ones you trust, and prefer self-hosted or privacy-friendly analytics.
- The banner and scripts are only on the public site, never the admin.
- Adding, changing and removing scripts is recorded in the [audit log](audit-log.md) and reaches the site at once.

## See also

- [Content → Third-party scripts and consent](../content.md#third-party-scripts-and-consent) and the CONSENT rules in [Business rules](../business-rules.md#third-party-scripts)
- [src/support/consent.rs](../../src/support/consent.rs), [src/http/handlers/admin/third_party_scripts.rs](../../src/http/handlers/admin/third_party_scripts.rs), [resources/js/admin/pages/admin/scripts/Form.vue](../../resources/js/admin/pages/admin/scripts/Form.vue)
