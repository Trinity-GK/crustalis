# Newsletter

The `newsletter` module keeps a mailing list and sends campaigns to it. Visitors sign up at `/newsletter` or from a `newsletter` block on a page, and confirm by email (double opt-in, or single opt-in if the site chooses it). Subscribers can have tags.

Campaigns are written in Markdown into one of the [email module](email.md)'s marketing templates, so they look like the rest of the site's email. Each one goes to an audience: a language, tags, where people signed up and when they confirmed. It's sent in batches from the queue, now or at a set time, and can be paused, resumed and cancelled. Its counts (sent, bounced, marked as spam, unsubscribed) come from the email module's sending log. Opens and clicks are tracked as the site and the campaign choose: counts only by default, off, or per person.

The module needs the `email` module, which `npm run module:add newsletter` adds with it.

## In the admin

**Subscribers.** **Admin → Newsletter** lists them with their **Status** (**Confirmed**, **Waiting for confirmation**, **Unsubscribed**), **Language**, **Tags** and **Consent** (when they agreed, and where: `/newsletter`, `block`, `import` or `account`). Filter by status (**Everyone** for all), by tag, and **Search by email**; the number of people listed shows beside the filters. Someone who unsubscribed can only subscribe again by signing up themselves. The tag button on a row sets that subscriber's tags: type one and press Enter. A tag nobody has anymore is deleted. Deleting a subscriber erases them, their tags and their consent record.

**Write and send a campaign**

1. Open **Campaigns** and press **New campaign**.
2. Fill in **Subject**, pick a **Template** (the site's marketing templates; the `newsletter` starter by default), and write the **Body** in Markdown. It goes where the template has `{{ content }}`; a template without that placeholder can't take a Markdown campaign.

   For full control, set **Written in** to **MJML, the whole email**. The body becomes the template's MJML in its language, with your Markdown already in it, and you edit the whole email from there. It has to keep `{{ unsubscribe_url }}`; `{{ subject }}` and the style placeholders work too. The template then only says it's marketing email. The MJML is the same for every language. Switching back to Markdown clears the body.
3. Under **Audience**, narrow down who gets it. The count at the top updates as you choose.
   - **Language**: one language, or **All languages**.
   - **Tags**: subscribers with any of the chosen tags. None chosen sends to everyone.
   - **Signed up on**: the sign-up page, a block on a page, or imported.
   - **Confirmed from** and **Confirmed until**.

   **Save this audience** keeps the language and the filters under a name you give it in a dialog; saving under a name the site already has replaces that one. **Saved audience** at the top of the card fills them in again in any campaign, and **Delete** removes the chosen one. A saved audience is a starting point: changing the fields afterwards doesn't change it, and campaigns already sent keep the audience they had. Saving and deleting are in the audit log.
4. Under **Tracking**, choose **Opens and clicks** (no more than the site allows; see below), and whether to **Add UTM tags to links to the site**.
5. Press **Save and preview**. The preview shows the email in its template, in each language the audience has (a tab per language), and the **Recipients** it would go to.
6. Press **Send a test to me** and check your inbox. The test uses the language of the tab you're on and isn't tracked.
7. Press **Send**. In **Send this campaign?**, choose **Now** or **At a set time**, and confirm.

The **Send** button is off until the site has a postal address (Admin → Settings → Email): marketing email has to show one (CAN-SPAM). While a campaign can still be sent, its page also checks the sender's domain and warns when it has no DKIM or DMARC record, which Gmail and Yahoo require of bulk senders ([Email delivery → Sender domain](email-delivery.md#sender-domain)).

**Keep a campaign as a template.** **Save as template** on a campaign's page asks for a name in a dialog and saves the campaign as a marketing template under **Admin → Email**: an MJML campaign as written, a Markdown one with its text in its template. Campaigns written in MJML can start from it; Markdown campaigns can't use it, since its text is no longer a `{{ content }}` placeholder.

**While it sends.** A scheduled campaign shows when it goes out, and **Unschedule** makes it a draft again. A campaign that's sending has **Pause** and **Cancel sending**, and its counts update on their own every few seconds. A paused one has **Resume**, which carries on where it stopped and never emails anyone twice. **Cancel sending** asks first, saying how many have it already and how many won't get it, then stops it for good. A time in the past for **At a set time** is refused in the send dialog, which stays open to pick another. **Send** is off while the audience is empty. Once sending has started, a campaign can't be edited or deleted.

**Counts.** A campaign's page shows:

- **Recipients**, **Sent**, **Waiting to send**, and **Not sent: on the suppression list**;
- **Bounced** and **Marked as spam**, with their share of what was sent, and **Unsubscribed**;
- **Opens**, **Clicks**, and **Clicks per link**, when the campaign is tracked.

The campaigns list shows each one's **Status** (**Draft**, **Scheduled**, **Sending**, **Paused**, **Sent**, **Cancelled**), **When** (the time a scheduled one goes out, else when it was sent or last changed) and **Sent / bounced / unsubscribed**. The counts come from the email module's sending log, and the campaign keeps them for after the log is pruned.

**Safety stops.** Mail providers act against senders whose email bounces or is marked as spam too often. After its first 500 emails, a campaign pauses itself when more than 5 in 100 have bounced or more than 30 in 10,000 (0.3%, Gmail's and Yahoo's ceiling for bulk senders) were marked as spam. Its page says which. Check the list, then **Resume** to carry on anyway; it doesn't stop again for that campaign. The two limits are settings under Admin → Settings → Email.

**Tracking.** **Open and click tracking** under Admin → Settings → Email sets the most any campaign may track:

| Choice | What's kept |
| --- | --- |
| **Counts only** (the default) | How many opens per campaign, and how many clicks per link. Nothing about who |
| **Per person** | Also who opened and clicked: an entry for each open and click of each email, kept as long as the sending log, in the person's data export and deleted with their account. Mention it in the site's privacy policy before turning it on |
| **Off** | Nothing; links stay as written |

Opens come from a 1×1 image in the email, at `/email/o/<token>`. Clicks go through `/email/c/<token>`, which counts the click and goes on to the link. The token is signed and holds the link, so the address can't send anyone anywhere else. Opens are an estimate: many mail apps load images for everyone (Apple Mail Privacy Protection) or for no one, so clicks are the figure to trust. Turning tracking down later stops counting for emails already sent, too.

**UTM tags.** With **Add UTM tags to links to the site**, links to the site get `utm_source=newsletter`, `utm_medium=email` and `utm_campaign=<the subject>`, so the [analytics](analytics.md) module can tell campaign visits apart. Links to other sites, and links that already have UTM tags, are left alone. **Add UTM tags to links to the site in new campaigns** (Admin → Settings → Email) sets the default.

**Import and export.** **Export CSV** downloads the site's subscribers with their consent record and tags. **Import CSV** reads a file with an `email` column and optional `locale`, `status` and `tags` columns; hovering the button explains the format. Both need `newsletter.export` on top of `newsletter.manage`.

These are in the audit log:

- creating, saving and deleting campaigns;
- sending, scheduling, unscheduling, pausing, resuming and cancelling them;
- deleting subscribers;
- imports and exports.

## Double or single opt-in

**Sign-up** under **Admin → Settings → Newsletter** chooses how a sign-up becomes a subscription:

- **Double opt-in** (the default): the visitor gets a confirmation email, and nothing else goes to the address until they click its link.
- **Single opt-in:** the sign-up counts at once. Anyone can then put any address on the list, and some countries (Germany, for one) expect double opt-in, so the setting says so. An address that unsubscribed, bounced or was marked as spam still gets a confirmation link, so nobody else can put it back on the list. The visitor sees the same answer either way.

Each subscriber's consent record says which it was (`opt_in`: `double` or `single`), and their data export includes it. Members who tick the box on a site that doesn't ask them to confirm their address are subscribed at once with single opt-in, and wait for the newsletter's link with double opt-in.

## Members

With **Offer the newsletter to members** on (**Admin → Settings → Newsletter**; off by default), the sign-up form shows an unticked **Email me news and offers** box, and **Settings → Profile** has the same switch under **Email from us**. The subscription's source is `account` (**Their account** in the audience filter).

- Ticking it with a confirmed address subscribes at once: the account's own confirmation already proved the address.
- Ticking it at sign-up subscribes once the member confirms their address with the link the site sends (`REQUIRE_EMAIL_VERIFICATION`). A site that doesn't ask for that sends the newsletter's own confirmation link instead.
- Unticking it unsubscribes, and puts the address on the suppression list like the unsubscribe link does. Ticking it again lifts that.

## Unsubscribing and the suppression list

Every campaign email has the subscriber's own unsubscribe link, and the `List-Unsubscribe` and `List-Unsubscribe-Post` headers for one-click unsubscribing in mail apps (RFC 8058). Unsubscribing also puts the address on the email module's suppression list for the newsletter, as a hash (`source:newsletter`). Signing up and confirming again is new consent, so it takes that entry off, and an "all marketing email" one made by unsubscribing elsewhere too. Suppressions from bounces and spam complaints stay.

Campaign sends check the suppression list, so an address that bounced, was refused by the provider or complained isn't emailed again. The campaign counts it under **Not sent: on the suppression list**. Signing up with such an address sends no confirmation email either; the visitor sees the usual answer.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `NEWSLETTER_ENABLED` | `true` | Serve sign-up on the site and **Admin → Newsletter**. `false` turns the module off |
| `NEWSLETTER_PER_MINUTE` | `60` | Campaign emails queued per batch; batches go a minute apart. The email module's `EMAIL_PER_MINUTE` caps what goes out across everything that sends |
| `TURNSTILE_SITE_KEY`, `TURNSTILE_SECRET_KEY` | unset | With both set, sign-up also needs a Cloudflare Turnstile check |

The sender, the email style, the postal address, tracking, UTM tags and the safety stops are the email module's settings, under **Admin → Settings → Email** ([Email templates](email.md#settings)).

Permissions: `newsletter.manage` ("Manage the newsletter") and `newsletter.export` ("Import and export newsletter subscribers"). Remove the module with `npm run module:remove newsletter`; its tables (`newsletter_subscribers`, `newsletter_campaigns`, `newsletter_tags`, `newsletter_subscriber_tags`, `newsletter_audiences`) stay.

## For developers

Plugins hear `newsletter.confirmed`, `newsletter.unsubscribed` and `newsletter.campaign_sent` ([plugin events](plugins.md#events)); events that name a person need the plugin's `people` capability and give it a token instead of the address.

The sign-up block, in a page body:

````markdown
```newsletter
text: One email a month with what's new.
button: Subscribe
tag: monthly
```
````

It renders a link to `/newsletter?source=block`, so it works without JavaScript and the page stays cacheable. `button` defaults to "Subscribe to the newsletter". `tag` gives people who sign up there that tag, only if the site already has a tag by that name, so visitors can't make tags.

A CSV to import:

```csv
email,locale,status,tags
ada@example.com,en,confirmed,members|beta
kenji@example.com,ja,,
```

A row is confirmed only if its status says `confirmed`; others wait until the person signs up themselves. Tags are separated by `|`. Addresses already on the list are skipped.

**Sending.** `delivery::start` counts the audience and queues `SendCampaignBatch`. Each batch:

- sends up to `NEWSLETTER_PER_MINUTE` emails through `cms_module_email::sending::send`, with source `newsletter` and reference `newsletter:<id>`;
- goes in subscriber id order, carrying on after the last subscriber reached;
- skips anyone the log already shows the campaign went to, so retries and resumes never email anyone twice;
- queues the next batch a minute later.

Each start and resume bumps the campaign's `run`, and a batch of an earlier run stops, so there's only one chain of batches. An email that can't be sent (a template that no longer compiles, say) pauses the campaign with the error.

Scheduled campaigns are started by `newsletter:send-scheduled`, every minute. Campaigns go out from a queue worker; without one running, a campaign stays at **Sending**.

**AI assistant tools** ([mcp](mcp.md)): `newsletter_overview` (reads subscriber and campaign counts) and `newsletter_campaign_draft` (writes a draft campaign in the `newsletter` template, for everyone in a language). Both need `newsletter.manage`. Sending stays a person's job in the admin.

The module implements `personal_data` and `forget`. A person's subscription and its tags are in their data export and are deleted with their account, matched by their confirmed email address ([Your data](your-data.md)). Their campaign emails, and opens and clicks kept per person, are in the email module's part.

**Audiences for other code.** `audiences.rs` offers the subscribers to code that sends by template key, such as [plugins](plugins.md#sending-email), through `MailHooks::mail_audiences` and `send_template`: `newsletter` (every confirmed subscriber), `newsletter:<locale>`, and each saved audience as `newsletter:audience:<id>`. A send to one is queued as `SendToAudience` batches at `NEWSLETTER_PER_MINUTE`, each subscriber in their language with their own unsubscribe link.

**Members.** `members.rs` implements `AccountHooks::account_choices` and `set_account_choice`. The `confirm_on_verification` listener confirms a pending `account` subscription when the kernel's `EmailVerified` event arrives.

## Limits and gotchas

- Confirming and unsubscribing both open a page with a button, so a mail scanner that opens links can't confirm or unsubscribe anyone.
- Signing up again never says whether an address is already on the list.
- Campaigns sent before 1.8 keep their Markdown look and their counts; they have no template.
- Exported cells that start with `=`, `+`, `-` or `@` get a leading `'`, so a spreadsheet doesn't run them.
- Sign-up is limited to five a minute per visitor, with the honeypot and timing check of the contact form.

## See also

- [Email templates](email.md), [Content → Newsletter](../content.md#newsletter), [Markdown and blocks](markdown-and-blocks.md)
- [modules/newsletter/src/delivery.rs](../../modules/newsletter/src/delivery.rs), [modules/newsletter/src/site.rs](../../modules/newsletter/src/site.rs), [modules/newsletter/src/admin](../../modules/newsletter/src/admin), [modules/email/src/tracking.rs](../../modules/email/src/tracking.rs)
