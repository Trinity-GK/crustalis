# Newsletter

The `newsletter` module keeps a mailing list and sends campaigns to it. Visitors sign up at `/newsletter` or from a `newsletter` block on a page, and confirm by email (double opt-in). Campaigns are written in Markdown, sent in batches from the queue, and tracked only by how many were sent, failed or unsubscribed.

## In the admin

**Subscribers.** **Admin → Newsletter** lists them with their **Status** (**Confirmed**, **Waiting for confirmation**, **Unsubscribed**), **Language** and **Consent** (when they agreed, and where: `/newsletter`, `block` or `import`). Filter by status (**Everyone** for all) and **Search by email**. Deleting a subscriber erases them and their consent record.

**Write and send a campaign**

1. Open **Campaigns** and press **New campaign**.
2. Fill in **Subject**, pick a **Language** or **All languages**, and write the **Body** in Markdown. Links stay as written: nothing is tracked.
3. Press **Save and preview**. The preview shows the email and the **Recipients** it would go to (only confirmed subscribers in that language).
4. Press **Send a test to me** and check your inbox.
5. Press **Send**, and confirm **Send this campaign?**.

The campaigns list shows each one's **Status** (**Draft**, **Sending**, **Sent**) and **Sent / failed / unsubscribed** counts. Once sent, a campaign can't be edited, deleted or sent again.

**Import and export.** **Export CSV** downloads every subscriber with their consent record. **Import CSV** reads a file with an `email` column and optional `locale` and `status` columns. Both need `newsletter.export` on top of `newsletter.manage`.

Creating, saving, deleting and sending campaigns, deleting subscribers, and imports and exports are in the audit log.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `NEWSLETTER_ENABLED` | `true` | Serve sign-up on the site and **Admin → Newsletter**. `false` turns the module off |
| `NEWSLETTER_PER_MINUTE` | `60` | Campaign emails sent per minute: each batch sends this many, then waits a minute |
| `MAIL_MAILER`, `MAIL_FROM_ADDRESS`, `MAIL_FROM_NAME` | | Where the emails go out from ([configuration.md](../configuration.md#mail)) |
| `TURNSTILE_SITE_KEY`, `TURNSTILE_SECRET_KEY` | unset | With both set, sign-up also needs a Cloudflare Turnstile check |

Permissions: `newsletter.manage` ("Manage the newsletter") and `newsletter.export` ("Import and export newsletter subscribers"). Remove the module with `npm run module:remove newsletter`; its tables (`newsletter_subscribers`, `newsletter_campaigns`) stay.

## For developers

The sign-up block, in a page body:

````markdown
```newsletter
text: One email a month with what's new.
button: Subscribe
```
````

It renders a link to `/newsletter?source=block`, so it works without JavaScript and the page stays cacheable. `button` defaults to "Subscribe to the newsletter".

A CSV to import:

```csv
email,locale,status
ada@example.com,en,confirmed
kenji@example.com,ja,
```

A row is confirmed only if its status says `confirmed`; others wait until the person signs up themselves. Addresses already on the list are skipped.

Campaigns go out from a queue worker. Without one running, a campaign stays at **Sending**.

**AI assistant tools** ([mcp](mcp.md)): `newsletter_overview` (reads subscriber and campaign counts) and `newsletter_campaign_draft` (writes a draft campaign). Both need `newsletter.manage`. Sending stays a person's job in the admin.

The module implements `personal_data` and `forget`: a person's subscription is in their data export and is deleted with their account, matched by their confirmed email address ([Your data](your-data.md)).

## Limits and gotchas

- Confirming and unsubscribing both open a page with a button, so a mail scanner that opens links can't confirm or unsubscribe anyone.
- Every campaign email has the subscriber's own unsubscribe link and `List-Unsubscribe` and `List-Unsubscribe-Post` headers for one-click unsubscribing in mail apps.
- Signing up again never says whether an address is already on the list.
- No tracking pixels, and links aren't rewritten, so there are no open or click counts.
- Exported cells that start with `=`, `+`, `-` or `@` get a leading `'`, so a spreadsheet doesn't run them.
- Sign-up is limited to five a minute per visitor, with the honeypot and timing check of the contact form.

## See also

- [Content → Newsletter](../content.md#newsletter), [Markdown and blocks](markdown-and-blocks.md)
- [modules/newsletter/src/delivery.rs](../../modules/newsletter/src/delivery.rs), [modules/newsletter/src/site.rs](../../modules/newsletter/src/site.rs), [modules/newsletter/src/admin](../../modules/newsletter/src/admin)
