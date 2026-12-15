# Plan: email campaigns, automated email and MJML templates

Status: **agreed plan**, mostly built ([where it stands](#phasing)). This page plans three email features and decides where each one
runs: in a WebAssembly plugin, in a compiled module, or in both. It ends with the
[decisions](#decisions) on the questions it raised and the [options admins get](#admin-options). The
plugin design is in [plugins.md](../plugins.md), what plugins can do today is in
[features/plugins.md](../features/plugins.md), and the release order is in the [roadmap](../roadmap.md).

## Summary

| Feature | Where it runs | Why |
| --- | --- | --- |
| 3. MJML templates | A new compiled module, `email`, which compiles MJML on the server with the `mrml` crate | Editing MJML needs a code editor and an HTML preview, which JSON screens can't draw. Core mail and every plugin need the same compiler and the same templates |
| 1. Campaigns | The `newsletter` module grows (decided): templates, audiences, scheduling, pausing and stats | It already sends in batches with double opt-in, unsubscribe links and data export. Bulk sending, consent and the address list should stay in compiled code |
| 2. Automated email | A first-party WebAssembly plugin, `auto-email`, on new host capabilities: `mail`, more events, and `defer` | It's rules plus "when X happens, send Y later", which is what plugins are for. It shows the plugin system doing real work, and it never sees the address list |

Everything that touches consent, the address list or the provider sits in the `email` module and
the `newsletter` module. Plugins send through the host, which checks suppressions, adds unsubscribe
links, counts sends and enforces limits. A plugin never gets a list of addresses, and sends to an
address of its own choosing only if an admin approves the separate `mail-anyone` capability for it.

**Admins choose.** Where there's more than one reasonable way to do something (tracking, member
opt-in, the look of every email, how much of core mail is editable, bounce handling, the MJML
compiler), the plan picks a safe default and makes the rest a setting, per site, under
**Admin → Email → Settings** ([Admin options](#admin-options)). Each change is in the audit log.

## What exists today

- **Kernel mail:** `src/mail.rs` holds the core emails (password reset, email verification, the
  two-factor alert, email changed), drawn from the views in `resources/views/mail/`. Modules use the
  shared `mail.markdown` view (a body of sanitized HTML, an optional button and fine print).
  `src/support/mail_providers.rs` sends through a provider chosen in Admin → Settings → Email
  (Resend, Postmark, Mailgun, SendGrid, Brevo or SMTP), or the `MAIL_MAILER` from `.env`. There is
  no bounce or complaint handling.
- **newsletter:** subscribers with double opt-in and a consent record, campaigns in Markdown, sent by
  `SendCampaignBatch` in batches of `NEWSLETTER_PER_MINUTE` a minute apart, each with its own
  unsubscribe link and `List-Unsubscribe` headers. Counts of sent, failed and unsubscribed; no
  tracking. Covered by `personal_data` and `forget`.
- **contact:** each message is emailed to the site's contact address. **comments:** moderators get an
  email per new comment. **forms:** each submission is emailed to the form's notify addresses.
  **notifications:** notices to staff and members by email, chosen per kind, with a daily digest.
- **Plugins:** no mail, no files, and the longest call is a scheduled run of 60 seconds. They hear
  only `page.created`, `page.updated`, `page.deleted` and `page.went_live`. Admin screens are JSON
  and show everything as text: tables, forms (text, long text, number, toggle, choice, date) and
  buttons. Records hold up to 64 KB each, site-wide or about one person.

## Feature 3: MJML templates (the `email` module)

This comes first, because features 1 and 2 send through it.

### Where it runs

A new compiled module, `email`, installed by default in the `site` and `everything` presets. MJML is
compiled **on the server**, with [`mrml`](https://crates.io/crates/mrml), a Rust implementation of
MJML, not in plugin code:

- one compiler version for the whole site, so a template looks the same whoever sends it;
- a template is compiled once when it's saved, not on every send, and not inside a plugin's fuel
  budget (MJML compiling would eat much of a 5-second admin-screen call);
- core mail can use the same templates, which a plugin can never provide;
- plugins stay small: they name a template, the host renders it.

A plugin that wants to compile MJML itself can still bundle `mrml` (it builds for WebAssembly), but
nothing in this plan needs that.

`mrml` covers most of MJML 4 but not every component. With it, a component it doesn't support is
refused on save with a clear error naming the component. An admin who needs full MJML can switch
the compiler to the official MJML API under Settings, with its application id and secret; the
settings page then says that template sources are sent to that service when saved.

### How a template works

- A **template** has a key (`welcome`, `campaign-default`), a name, a **kind** (`marketing` or
  `transactional`) and one **version** per save. Each version holds the MJML source per language, a
  subject per language, the compiled HTML and a plain-text version made from it.
- **Variables:** the MJML holds placeholders such as `{{ name }}` and `{{ unsubscribe_url }}`. Saving
  compiles the MJML to HTML once; each send fills the placeholders in, escaped, with the same
  template engine as `resources/views`. Saving checks that every placeholder survived compiling and
  lists the variables the template uses, so senders know what to pass.
- **Layouts:** a template can be a `layout` with a `{{ content }}` slot. Campaign templates are
  usually a layout plus a Markdown body (the way campaigns are written today).
- **Checks on save:** MJML errors from `mrml` shown by line; source up to 256 KB; a warning when the
  compiled HTML passes 102 KB (Gmail clips longer messages); a marketing template without
  `{{ unsubscribe_url }}` gets the host's footer added, with a warning; images without `alt` text
  are flagged.
- **Preheader:** each version has an optional preheader per language (the preview line mail apps
  show after the subject), written into `mj-preview`.
- **Versions:** every save is a new version with who saved it and an optional note. Sends record the
  version they used. Restoring copies an old version to a new one; versions are never edited.
- **Per site:** templates belong to a site, like everything since 1.2. Starter templates (a layout,
  a campaign and a plain transactional one) are seeded for each site, in the starter look the admin
  picks: **Plain**, **Newsletter** or **Announcement**.
- **Email style:** every template gets `{{ style.* }}` variables from the site's email style: logo,
  colours (background, text, links, buttons), fonts, button shape, content width, and the footer
  (address and text). Changing the style restyles every template that uses it, without touching
  MJML. The starter templates use it throughout; hand-written MJML may use as much of it as it
  likes.

### Data

Real tables, owned by the module:

| Table | Holds |
| --- | --- |
| `email_templates` | `site_id`, `key`, `name`, `kind`, `is_layout`, `layout_id`, `current_version_id` |
| `email_template_versions` | `template_id`, `locale`, `subject`, `mjml`, `html`, `text`, `variables`, `note`, `created_by` |
| `email_suppressions` | `site_id`, `address_hash` (SHA-256 of the normalized address), `scope` (`marketing` or `all`), `reason` (`unsubscribed`, `bounced`, `complained`, `manual`), `source`, `created_at` |
| `email_sends` | `site_id`, `source` (`newsletter`, `core`, `plugin:<id>`), `template_id`, `version_id`, `user_id` or `address_hash`, `kind`, `status` (`queued`, `sent`, `failed`, `bounced`, `complained`), `provider_message_id`, `error`, `opens`, `clicks`, timestamps |
| `email_settings` | `site_id` and the [admin options](#admin-options) as JSON; secrets (bounce mailbox password, MJML API secret) encrypted |
| `email_events` | Only with per-person tracking: `send_id`, `kind` (`open`, `click`), `url`, `created_at` |

No template holds personal data. The suppression list keeps a hash, not the address (see
[Consent and compliance](#consent-and-compliance)). The send log and `email_events` are pruned by
`cms:prune` after the number of days set under Settings (90 by default).

### The sending path

One function in the module, used by the newsletter, by core mail once it moves over, and by the
plugin host: render the template for a recipient and language, check the suppression list, apply
the site's rate limit, add the unsubscribe headers for marketing mail, queue the send, and write
`email_sends`. The site-wide rate (`EMAIL_PER_MINUTE`, replacing `NEWSLETTER_PER_MINUTE`, which stays
as an alias in 1.x) is shared by everything that sends, so a campaign and an automation can't
together go over the provider's limit.

### Admin

Under **Admin → Email** (permission `email.templates` to edit, `email.manage` for suppressions and the
log):

- **Templates:** a list with kind, languages and last change. The editor is a Vue page in the
  module: MJML in a code editor on the left, the preview on the right with **Desktop** and **Mobile**
  widths, a language switch, sample values for the variables, **Send a test to me**, and the version
  history with **Compare** and **Restore**.
- The preview is an `iframe` loading `/admin/email/templates/{id}/preview`, a route with its own
  strict CSP (`default-src 'none'; style-src 'unsafe-inline'; img-src https: data:; sandbox`), so the
  email's inline styles render without loosening the admin's CSP, and nothing in it runs.
- **Suppressions:** list, search by address (hashed before the lookup), add and remove, each in the
  audit log.
- **Sending log:** filter by source, status and date. An overview card shows sends in the last 7
  days and the bounce rate.
- **Style:** the email style above, with a live preview of a starter template beside the form.
- **Settings:** the [admin options](#admin-options).

### Core mail on templates

The core emails in `src/mail.rs` (password reset, email verification, the two-factor alert, email
changed) can follow the site's email too. The admin picks how far, under Settings:

| Core mail | Effect |
| --- | --- |
| **Built-in** | As today |
| **Site style** (default) | The built-in wording, in the site's email style (logo, colours, fonts, footer) |
| **Editable** | Seeded templates (`core.reset-password`, `core.verify-email`, …) that staff with `email.templates` may rewrite |

Whatever the choice, if a core email fails to render the built-in view is used and the error is
logged, so a broken template never locks anyone out, and the link and the expiry wording can't be
removed (saving refuses a core template without `{{ url }}`). This needs a small kernel hook
("render this core email through a module if one answers") so the kernel keeps working without the
`email` module. It's the last phase because it touches sign-in.

## Feature 1: campaigns (the `newsletter` module grows)

### Where it runs

In the `newsletter` module, which then `requires` `email`. **Decided:** campaigns extend the
newsletter module rather than becoming a separate plugin. Bulk sending runs on the queue, in the
batches the module already has. A plugin isn't a good fit here: it can't send in bulk, can't draw an
HTML preview, and shouldn't hold the subscriber list.

### What it adds

- **Templates:** a campaign picks a marketing layout from the `email` module and is written in
  Markdown into its `{{ content }}` slot, or as full MJML for people who want it. Campaigns can be
  saved as reusable templates.
- **Audiences:** confirmed subscribers, narrowed by language, by **tag** (new: tags on subscribers,
  set by hand, by CSV import or by the sign-up block's `tag:` line) and by sign-up source or date.
  Saved audiences can be reused. The editor shows the live count.
- **Members who opted in:** when the admin turns on **Offer marketing email to members**, the
  account settings and the sign-up form get an unticked box, "Email me news and offers". Ticking it
  makes a confirmed subscription tied to the user (their address is already verified), with
  `source = account`; unticking it unsubscribes. Members are then an audience like any other, and
  other modules may offer more through an `audiences` hook.
- **Preview:** each language the audience has, with a real subscriber's values or sample ones, and a
  test send.
- **Schedule:** send now or at a date and time; a scheduled campaign is picked up by the minute
  schedule. **Pause**, **Resume** and **Cancel** while sending; batches already carry on after the
  last subscriber reached, so pausing is safe.
- **Counts:** per campaign, sent, failed, bounced, complained and unsubscribed, from `email_sends`
  and the unsubscribe page.
- **Tracking (the admin's choice):** **Counts only** by default: opens and clicks per campaign and
  per link, the figures every campaign tool shows, with nothing stored about who. The admin may turn
  it **Off**, or up to **Per person** (who opened and clicked, kept in `email_events`). Each
  campaign can then turn tracking down, never up. Opens come from a pixel at `/email/o/{token}`, clicks from links rewritten to
  `/email/c/{token}`, which only redirect to the links in that email (so they can't be used as an
  open redirect). The screens say that opens are estimates, since many mail apps load images for
  everyone or for no one (Apple Mail Privacy Protection), so click rates are the figure to trust.
- **UTM tags:** an option to add `utm_source=newsletter`, `utm_medium=email` and
  `utm_campaign=<slug>` to links to the site, so the analytics module can tell campaign visits
  apart. Off by default.
- **Safety stops:** a campaign pauses itself when its bounce rate passes 5% or its complaint rate
  passes 0.3% after the first 500 sends (Gmail's and Yahoo's ceiling for bulk senders), and the
  campaign's page says why. The admin can change both thresholds or resume anyway.

### Data

Real tables: `newsletter_campaigns` gains `template_id`, `audience` (JSON filter), `scheduled_at`,
`paused_at`, `tracking`, `bounced_count`, `complained_count`, `open_count` and `click_count`.
Subscribers gain a nullable `user_id` for members who opted in. New `newsletter_tags` and
`newsletter_subscriber_tags`, and `newsletter_audiences` for saved filters. Subscribers' tags go in
their data export and are deleted with them.

### Admin

The existing **Admin → Newsletter** screens, with a template choice, an audience builder with a
count, preview tabs per language, a date and time to send, and Pause, Resume and Cancel. Each is in
the audit log, like sending today.

### Events it raises

`newsletter.confirmed` and `newsletter.unsubscribed` (for feature 2's welcome email and for plugins),
and `newsletter.campaign_sent`.

## Feature 2: automated email (the `auto-email` plugin)

### Where it runs

A first-party WebAssembly plugin, built from the SDK and signed like any other. It keeps rules,
hears events, waits, and asks the host to send. Admins install it from Admin → Plugins and approve
its capabilities, so it's also the reference for third-party plugins that send mail.

A **rule** is: a **trigger** (an event, with optional conditions on its data, such as "only posts" or
"only the form `quote`"), an **audience** (who gets it), a **template** (from the `email` module), a
**delay** (none, minutes, hours or days) and an **on/off** switch. Examples:

| Trigger | Audience | Template | Delay |
| --- | --- | --- | --- |
| `contact.received` | The person who wrote in | `contact-thanks` | none |
| `form.submitted` (form `quote`) | The person who sent it, and staff with `forms.manage` | `quote-received` | none |
| `user.registered` | The new user | `welcome` | 1 hour |
| `newsletter.confirmed` | The subscriber | `newsletter-welcome` | none |
| `comment.approved` | The comment's author | `comment-live` | none |
| `page.went_live` (posts) | Subscribers in the post's language | `new-post` | 30 minutes |

### New host capabilities

All additive to the WIT interface. 1.7 ships `cms:plugin@1.0.0` as planned, with the new events
(they need no new functions); the functions below go into `cms:plugin@1.1.0` in 1.8. Plugins built
for 1.0.0 keep working.

**`mail`: send a template email.** One new host function:

```wit
variant recipient {
    /// A user of this site, by id.
    user(u64),
    /// Every staff member with this permission on this site.
    staff(string),
    /// A person an event named: the opaque token from the event's data.
    person(string),
    /// The address in one of the plugin's own settings, as an admin typed it.
    setting(string),
    /// A named audience, such as `newsletter` or `newsletter:ja` (marketing only).
    audience(string),
}

record mail {
    to: recipient,
    /// The key of a template in the email module.
    template: string,
    /// Values for its variables, as a JSON object.
    data: string,
    /// Sends with the same key go once per recipient, within 30 days.
    once: option<string>,
}

send-mail: func(mail: mail) -> result<u64, string>;   // the send's id, queued
list-templates: func() -> result<list<tuple<string, string>>, string>;   // key, name
list-audiences: func() -> result<list<tuple<string, string, u32>>, string>;   // key, label, size
```

What it may not do, and what the host does around each send:

- **No raw addresses by default.** A plugin sends to users, staff, audiences, an address an admin
  typed into its settings, or a **person token** from an event. Tokens are opaque, tied to the
  plugin and the site, and expire after 30 days, so a plugin can answer someone who wrote in without
  being able to mail an address of its choosing. That stops a plugin from becoming a spam relay.
- **`mail-anyone`, if the admin allows it.** A plugin that really needs to mail any address (say, a
  booking plugin mailing the address a visitor typed on its page) asks for the separate
  `mail-anyone` capability, adding `address(string)` to the recipients. The approval screen marks it
  in red, it's off unless approved, it sends transactional templates only, and its limits start
  lower (50 an hour, 200 a day), which the admin can change.
- **Not everywhere.** Available in events, schedules, admin screens and AI tools; not while a block
  renders or a check runs, and not in public routes (`handle-request`), which anyone can call.
- **Kind comes from the template.** A marketing template may go only to an audience of people who
  consented (newsletter subscribers, including members who opted in), and the host adds the unsubscribe
  link and headers. A transactional template may not go to an audience.
- **Limits:** per plugin and site, 200 emails an hour and 1,000 a day by default; no recipient gets
  more than 5 a day from one plugin; an audience send counts each recipient. The admin can lower or
  raise the limits when approving. Over a limit, `send-mail` returns an error and the send is logged
  as refused.
- **The suppression list** applies to every send, and every send is in `email_sends` under
  `plugin:<id>`.
- **Approval:** the plugin's page lists "May send email" with the recipient kinds it declares
  (`"mail": { "to": ["person", "staff", "audience"] }` in `plugin.json`) and its limits. An update
  that adds a recipient kind is switched off until reviewed, like any other new capability.

**`defer`: run later.** `defer: func(seconds: u32, name: string, data: string) -> result<_, string>`
queues an `on-event` call to the plugin itself with the name `later.<name>`, up to 30 days ahead, at
most 10,000 pending per plugin and site. Deferred calls are a host table (`plugin_deferred`), so they
survive restarts, are dropped when the plugin is removed or switched off, and are covered by data
export and deletion when their data holds a person token (the host tracks which tokens it handed
out). This is how a rule waits an hour before a welcome email.

**Events about more than pages.** A generic kernel event, `Announced { site_id, name, data, people }`,
that any module can emit; the `plugins` module turns it into `on-event` calls for plugins that list
the name. `people` maps a field such as `author` to a user id or address, which the host replaces
with a person token before the plugin sees it. The kernel keeps working with no listener, and
modules don't need to know about plugins.

| Event | Raised by | Data (besides person tokens) | Capability |
| --- | --- | --- | --- |
| `comment.created`, `comment.approved` | comments | comment id, page id, page title and url, the author's name | `people` |
| `contact.received` | contact | message id, the sender's name, the subject line | `people` |
| `form.submitted` | forms | form key, submission id, the answers | `people` |
| `user.registered`, `user.verified` | kernel (`Registered` exists; verified is new) | user id, name, language | `people` |
| `newsletter.confirmed`, `newsletter.unsubscribed` | newsletter | subscriber id, language, tags | `people` |
| `newsletter.campaign_sent` | newsletter | campaign id, subject, counts | `content` |
| `page.*` (existing) | kernel | as today | `content` |

`people` is a new capability ("hear events about people"), because these events carry names and
answers that `content` (published pages) doesn't. The approval screen says so in those words.

**JSON screens.** Small additions: a `link` section (to another admin page, such as a template
in the email module), and a `datetime` field kind. Everything else the plugin needs (tables, forms
with choices filled from `list-templates` and `list-audiences`, buttons) exists today.

### Data

- **Rules:** plugin `records`, collection `rules`, one JSON value per rule. No personal data.
- **Counts:** plugin `records`, collection `stats`, per rule and day (sent, refused, failed).
- **Who already got a rule's email:** not in the plugin at all. The rule's id goes in `once`, and the
  host dedupes per recipient for 30 days, so the plugin never stores who it emailed.
- **Waiting sends:** the host's `plugin_deferred` table, above.
- **`user_records`** only if a rule needs per-person state the host doesn't cover (none in this plan).

### Admin

Screens drawn from the plugin's JSON:

- **Rules:** a table of trigger, audience, template, delay, sent in the last 30 days and on/off, with
  **Add rule**, **Pause** and **Delete**.
- **Rule form:** trigger (choice), conditions (text, such as `kind = post`), audience (choice from
  `list-audiences`, plus the event's people and staff by permission), template (choice from
  `list-templates`, with a link to edit it), delay (number and unit), and **Send a test to me**.
- **Activity:** recent sends and refusals per rule, from its `stats` records; the full log is in the
  email module.
- An overview card: emails sent today and anything refused.

## Consent and compliance

- **Marketing and transactional.** Every template has a kind. Marketing goes only to people who
  consented, always carries an unsubscribe link and `List-Unsubscribe` and `List-Unsubscribe-Post`
  headers (RFC 8058), and respects every suppression. Transactional mail answers something the person
  did (wrote in, signed up) and respects `all` suppressions (bounces and complaints), not marketing
  unsubscribes.
- **Double opt-in** stays the newsletter's default: only confirmed subscribers are in any audience.
  Imported addresses stay unconfirmed unless the CSV says otherwise, as today. The admin may switch
  sign-up to single opt-in under Settings, after a warning that some countries (Germany, for one)
  expect double opt-in; each subscriber's consent record says which it was.
- **Unsubscribe.** The newsletter's token page stays and also writes a `marketing` suppression with
  `source = newsletter`. Marketing sent by a plugin gets an unsubscribe link to the `email` module's
  page (`/email/unsubscribe/{token}`), which offers "from this" and "from all marketing email". Both
  pages need a button press, so mail scanners can't unsubscribe anyone.
- **Bounces and complaints.** The `email` module takes signed webhooks from the providers the site
  already supports (Resend, Postmark, Mailgun, SendGrid, Brevo) at `/email/webhooks/{provider}`,
  checking each provider's signature. A hard bounce or a spam complaint suppresses the address
  (`all`); by default three soft bounces in 30 days do too (the admin sets the number). SMTP has no
  webhooks, so for SMTP the admin may add a **bounce mailbox**: an IMAP mailbox the module checks
  every 10 minutes for delivery reports, matched to sends by a `Return-Path` such as
  `bounces+{send}@example.com`. Without one, bounces over SMTP aren't seen, and the settings page
  says so.
- **Sending limits:** the site-wide `EMAIL_PER_MINUTE`, per-plugin hourly and daily limits, at most 5
  a day per recipient from one plugin, and the 30-day `once` dedupe.
- **Data export** (`personal_data`): the person's subscription and tags (as today), their sends from
  the log (date, template, status), their opens and clicks if tracked per person, their
  suppressions, and plugin `user_records` (as today).
- **Deletion** (`forget`): subscription, tags, sends, opens and clicks, and deferred plugin calls about them are
  deleted. Suppressions stay as a hash of the address with no other data, so that someone who
  unsubscribed or complained isn't emailed again if the address comes back. This is the usual
  reading of keeping a suppression list under GDPR; the docs will say so.
- **Tracking** is counts only by default, which stores nothing about a person. Turning on **Per
  person** asks the admin to confirm the site's privacy text mentions it. Tracking applies to
  marketing email only unless they also tick **Track transactional email**, and never to core mail.
- **Postal address:** marketing email can't be sent while the footer's postal address is empty, as
  CAN-SPAM requires and the big campaign tools enforce. Transactional email doesn't need it.

## Deliverability

What Gmail's and Yahoo's rules for bulk senders (since 2024) and the providers expect, built in
rather than left to each site:

- **Domain check:** Settings shows whether the sender's domain has SPF, DKIM and DMARC records (a DNS
  lookup when the page opens and on **Check again**), with the records to add for the chosen
  provider. Sending campaigns from a domain without DKIM and DMARC shows a warning on the campaign
  before sending.
- **One-click unsubscribe** (RFC 8058) on all marketing mail, honoured at once (the rules allow two
  days).
- **Bounce and complaint handling** as above, and the safety stops on campaigns.
- **Plain-text part** with every email, and a `Message-ID` on the sender's domain.
- **Sending rate** shared by everything that sends, so a campaign and automations together stay
  within the provider's limit.
- Every send is in `email_sends`; changes to templates, suppressions, rules and campaigns are in the
  audit log.

## Phasing

1.7 (WebAssembly plugins) is still in progress. This plan proposes a **1.8, Email** release, with
one small piece pulled into 1.7 so the plugin interface gets it before 1.7 ships. Each step is its
own pull request, updates its guide in `docs/features/`, the generated `docs/modules/` pages and the
examples module's demos, and ships Japanese for every new string.

1. **Events for plugins (1.7).** The `Announced` kernel event, the `people` capability and the events
   in the table above, raised by comments, contact, forms, the kernel and the newsletter.
   *Done when* a test plugin listing `contact.received` hears it with a person token and no address,
   and without `people` it's refused at install.
2. **The `email` module: templates (1.8).** Tables, MJML through `mrml` (and the MJML API option),
   versions per language, the editor with the sandboxed preview, the email style and starter looks,
   preheaders, Settings with the domain check, test sends, the shared sending path and its rate.
   *Done when* an admin writes an MJML template, previews it at mobile and desktop width in two
   languages, sends a test, and restores an older version, and tests cover compile errors and
   escaping of variables.
3. **Suppressions, the send log and bounces (1.8).** The two tables, the unsubscribe page, provider
   webhooks with signature checks, the bounce mailbox for SMTP, data export and deletion, pruning.
   *Done when* a signed Postmark bounce suppresses an address, the next send to it is refused and
   logged, and `forget` leaves only the hash.
4. **Campaigns (1.8).** The newsletter on the sending path: templates, tags, audiences, preview per
   language, scheduling, pause, resume and cancel, the new counts, the member opt-in, and the
   tracking choices, UTM tags, the safety stops and the postal-address rule.
   *Done when* a campaign scheduled for a tagged audience goes out at its time in batches, skips
   suppressed addresses, can be paused and resumed without sending anyone twice, and shows its
   counts; and with tracking set to **Counts only** no `email_events` rows exist.
5. **The `mail` and `defer` host capabilities (1.8).** `send-mail`, `list-templates`,
   `list-audiences`, person tokens, limits, the approval screen, `plugin_deferred`, and the `link` and
   `datetime` JSON additions, and `mail-anyone`. SDK wrappers and the countdown example sending one
   email.
   *Done when* a plugin sends a template email to staff from an event and to a person token after a
   delay, is refused over its limit and to a raw address, and the admin sees all of it on the
   plugin's page before switching it on.
6. **The `auto-email` plugin (1.8).** Rules, screens, card, signed, in
   `modules/plugins/examples/auto-email` so the CMS's tests build it on every change; it moves to its
   own repository once the plugin template repository exists.
   *Done when* an admin installs it from a file and sets up "contact form → thank-you now" and
   "post went live → subscribers in its language after 30 minutes", both arrive once, and the
   plugin's tests cover conditions, delay, dedupe and suppression.
7. **Core mail on templates (1.8 or later).** The three core mail choices, with the fallback to the
   built-in views.
   *Done when* the reset email carries the site's logo out of the box, an admin switches to
   **Editable** and rewrites it, and a deliberately broken version still sends the built-in one
   and logs why.

Steps 2 to 4 don't depend on plugins, so they can start while 1.7 finishes.

**Status:** every step is done.

- **Step 1:** modules announce events with the kernel's `Announced`, and plugins with the `people` capability hear them with person tokens (docs/features/plugins.md#events-about-people).
- **Step 2:** templates, the editor and preview, the email style, Settings and test sends are in (docs/features/email.md), with the MJML API as an option beside `mrml` under Admin → Email → MJML compiler, for the whole installation, cached, and falling back to `mrml` when the API can't be reached. The sender domain check is in the kernel, under Admin → Settings → Email delivery (docs/features/email-delivery.md#sender-domain), and campaigns warn before sending from a domain without DKIM or DMARC.
- **Step 3:** suppressions, the send log, the unsubscribe page, bounce handling (Admin → Email → Bounces) with signed webhooks from each provider, and the soft-bounce limit, log retention and unsubscribe choices as settings under Admin → Settings → Email.
- **Step 4:** campaigns with templates, double or single opt-in as a setting with its warning (each consent record says which), tags, scheduling, pausing and the new counts (docs/features/newsletter.md); tracking, the UTM default and the safety stops as settings; saved audiences; the member opt-in, through a kernel hook, `Module::account_choices`, that shows a module's choices on the sign-up form and the profile page; and campaigns written in full MJML, or kept as templates.
- **Step 5:** `cms:plugin@1.1.0` adds `send-mail`, `list-templates`, `list-audiences` and `defer`, behind the `mail`, `mail-anyone` and `defer` capabilities, with the limits, the approval screen and the `link` and `datetime` screen additions (docs/features/plugins.md#sending-email). The plugins module sends through a kernel hook (`support::template_mail`) that the email and newsletter modules answer, so it depends on neither. The mail record also takes the recipient's `locale`. Plugins built for 1.0.0 keep working.
- **Step 6:** `auto-email` is in `modules/plugins/examples/auto-email` (docs/features/plugins.md#automated-email). Its rules send to the person an event is about, staff (all, or only those with one permission), subscribers in the item's language or a newsletter audience. The delay is in minutes, hours or days. It's signed when it's packed with `PLUGINS_SIGNING_KEY`; nothing publishes a signed build yet.
- **Step 7:** the account emails are on templates. The kernel's mailer asks the modules for an edited version before it sends, so account email doesn't depend on the `email` module.

## Decisions

The questions this plan raised, with what was chosen. Where a choice is a matter of taste or of
local law, admins get it as a setting, and the plan's pick is the default.

| Question | Decision |
| --- | --- |
| Campaigns as a plugin or in the newsletter? | The newsletter module grows |
| Marketing to members? | Yes, as an unticked opt-in on the account and at sign-up, offered only when the admin turns it on |
| Open and click tracking? | Counts only by default (what campaign tools show, with no personal data); the admin may turn it off or up to per person |
| Restyling core mail? | Site style by default, so every email looks like the site; the admin may go back to built-in or make them editable, always with the built-in fallback |
| Interface version for mail? | 1.7 ships `cms:plugin@1.0.0` with the new events; `send-mail` and `defer` come in `cms:plugin@1.1.0` in 1.8 |
| Plugins mailing any address? | Only with the separate `mail-anyone` capability, marked in red and off unless the admin approves it |
| Where `auto-email` lives? | `modules/plugins/examples/auto-email` for now, tested with the CMS; its own repository once the template repository exists |
| Bounces over SMTP? | An optional bounce mailbox the admin sets up |
| MJML that `mrml` doesn't support? | Refused with a clear error; the admin may switch to the official MJML API instead |
| Double opt-in? | On by default; the admin may switch to single opt-in after a warning |
| Postal address? | Required for marketing email, as CAN-SPAM and the big campaign tools require |
| Deliverability? | SPF, DKIM and DMARC checks, one-click unsubscribe, and campaigns that pause at 5% bounces or 0.3% complaints |

## Admin options

Per site, under **Admin → Email → Settings** (permission `email.manage`) unless another place is
named. `.env` values, where listed, are the default for a new site.

| Option | Choices | Default |
| --- | --- | --- |
| **Sender** | From name and address, reply-to address | The site's name, `MAIL_FROM_ADDRESS` |
| **Email style** (Admin → Email → Style) | Logo, colours (background, text, links, buttons), fonts, button shape, content width, footer text | From the site's theme |
| **Starter look** | Plain, Newsletter or Announcement, for the seeded templates | Plain |
| **Postal address in the footer** | Text; marketing email can't be sent while it's empty | Empty |
| **Core mail** | Built-in, Site style, Editable | Site style |
| **MJML compiler** | Built-in (`mrml`), or the MJML API with its id and secret | Built-in |
| **Tracking** | Off, Counts only, Per person; and **Track transactional email** | Counts only, unticked |
| **UTM tags on links** | On or off | Off |
| **Safety stops** | Bounce and complaint rates at which a campaign pauses | 5% and 0.3% |
| **Unsubscribe link offers** | "From this list" and "from all marketing", or only "from all marketing" | Both |
| **Offer marketing email to members** | On or off | Off |
| **Double opt-in** (Admin → Newsletter → Settings) | Double or single | Double |
| **Sending rate** | Emails per minute for the whole site | `EMAIL_PER_MINUTE`, 60 |
| **Plugin limits** | Default hourly and daily limits for plugins that send mail; each plugin's own limits are set when it's approved | 200 an hour, 1,000 a day |
| **Bounces** | Soft bounces before an address is suppressed; the bounce mailbox for SMTP (host, user, password, `Return-Path`) | 3 in 30 days; no mailbox |
| **Keep the log** | Days to keep `email_sends` and `email_events` | 90 |

Some things stay fixed on purpose, because turning them off would break the law or the mail
providers' rules: marketing email always carries an unsubscribe link, the one-click
`List-Unsubscribe` headers and the postal address, every send checks the suppression list, and hard
bounces and complaints always suppress the address.

## Later

Common in campaign tools but not part of 1.8: subject-line A/B tests, sending at each subscriber's
local time, a preference centre with topics instead of tags, and removing subscribers who haven't
opened anything for a long time (which needs per-person tracking).
