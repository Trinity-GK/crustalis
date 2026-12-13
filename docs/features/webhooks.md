# Webhooks

The `webhooks` module tells other services when content changes: a static-site rebuild, a search index, a chat channel. Every active webhook gets a signed `POST` of JSON when a page or entry is created, updated, trashed or goes live.

## In the admin

**Add a webhook**

1. Open **Admin → Webhooks** and press **New webhook**. Confirm your password if asked.
2. Give it a **Name** and an **Address**: an `https://` address on the internet. Private networks and this server are refused.
3. Leave **Active** ticked (paused webhooks are sent nothing) and press **Save**.
4. On the edit screen, copy the **Signing secret** for the receiving service. **New secret** replaces it, after asking: the old one stops working at once.
5. Press **Send a test** to post a `ping`.

The list shows each webhook's **Last delivery** (its HTTP status, or "Couldn't connect"), or **Paused**. Adding, changing, viewing the secret and removing all need a recently confirmed password ([Sudo mode](sudo-mode.md)), and each change is in the audit log.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `WEBHOOKS_ENABLED` | `true` | Serve **Admin → Webhooks** and send changes. `false` sends nothing and the screen is a `404` |

Permission: `settings.manage` (the core's; the module adds none). Remove the module with `npm run module:remove webhooks`; its table (`webhooks`) stays.

Deliveries go out from the queue, so a queue worker must run.

## For developers

**Events.** `page.created`, `page.updated` (including translations and the trash), `page.deleted` and `page.went_live` (a scheduled item's time came), plus `ping` from **Send a test**. Entries of every content type are sent as `page.*` too. The event name is also in the `X-CMS-Event` header.

```json
{
  "id": "0193b2c4-…",
  "event": "page.updated",
  "created_at": "2026-12-12T09:30:00Z",
  "data": {
    "page": {
      "id": 4, "title": "About", "slug": "about", "path": "company/about", "status": "published",
      "live": true, "trashed": false, "published_at": "…", "updated_at": "…",
      "url": "https://example.com/pages/company/about"
    }
  }
}
```

**Verifying a delivery.** The `X-CMS-Signature` header is `t=<unix seconds>,v1=<hex>`, where the hex is HMAC-SHA256 of `"{t}.{raw body}"` with the webhook's secret ([delivery.rs](../../modules/webhooks/src/delivery.rs)). A receiver in Node.js:

```js
import { createHmac, timingSafeEqual } from 'node:crypto';

export function verify(rawBody, header, secret, toleranceSeconds = 300) {
    const parts = Object.fromEntries(header.split(',').map((part) => part.split('=')));
    const age = Math.abs(Date.now() / 1000 - Number(parts.t));
    if (!parts.t || !parts.v1 || age > toleranceSeconds) return false;

    const expected = Buffer.from(createHmac('sha256', secret).update(`${parts.t}.${rawBody}`).digest('hex'));
    const given = Buffer.from(parts.v1);
    return given.length === expected.length && timingSafeEqual(given, expected);
}
```

Hash the body exactly as it arrived, before parsing it, and refuse old timestamps so a captured delivery can't be replayed.

**How deliveries are sent.** The module's `#[listener]`s on the page model's events queue a `DeliverWebhook` job per active webhook ([listeners.rs](../../modules/webhooks/src/listeners.rs), [Events and listeners](events-and-listeners.md)). A test that nothing is sent while the module is off, from [tests/mod.rs](../../modules/webhooks/tests/mod.rs):

```rust
fn switched_off() -> Application {
    app::testing::with_module("webhooks", false).create()
}

#[laravel::test(app = switched_off)]
async fn webhooks_switched_off_send_nothing(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    create!(Webhook::factory() { url: "https://hooks.example.com/cms" }).await?;
    let queue = laravel::queue::fake();

    Page::factory().create().await?;

    queue.assert_nothing_pushed();
    app.get("/admin/webhooks").acting_as(&admin).await.assert_not_found();
    Ok(())
}
```

**AI assistant tool** ([mcp](mcp.md)): `webhooks_list` reads the webhooks and their latest delivery, never the secrets (needs `settings.manage`).

## Limits and gotchas

- Only public `https://` addresses: no credentials in the address, no `localhost`, single-label or `.internal` names, and no private, loopback, link-local or reserved IPs. The check runs when saved and again at delivery, through a resolver that drops internal addresses.
- Redirects aren't followed. Each request has 10 seconds.
- A failed delivery, or any answer other than 2xx, is retried: 6 attempts in all, over about seven hours (30 s, 2 min, 10 min, 1 h, 6 h). Pausing a webhook drops its queued retries.
- The secret is stored encrypted and shown only on the edit screen.

## See also

- [Content → Webhooks](../content.md#webhooks), HOOK rules in [Business rules](../business-rules.md#webhooks)
- [modules/webhooks/src/delivery.rs](../../modules/webhooks/src/delivery.rs), [src/support/public_urls.rs](../../src/support/public_urls.rs)
