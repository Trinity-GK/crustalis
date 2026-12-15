# Plan: building blocks for member-driven sites

Status: planned for 2.3 to 2.5 ([roadmap](../roadmap.md#2x-features-without-breaking-anything)). Step 0 (search ready for Meilisearch) is done, and 2.0, whose accounts and media modules the blocks build on, is released. The write API (block 10) comes first, as 2.1, because it needs none of the others.

## Why

People asked whether a site where members post things, talk to each other and pay for something (a classifieds board, a directory, a community, a small marketplace) could be built on the CMS. Most of what such sites need isn't specific to any one of them: profiles, things members submit, private messages, reviews, reports, saved searches, payments. This plan adds those as separate, general modules. Each is useful on its own, and none of them is a marketplace.

What stays out on purpose is the part that is a business and a legal question rather than a feature: holding money for others, paying sellers out, fees, orders, shipping and disputes. A site that needs those writes its own module on top of these blocks. In Japan, holding a buyer's money until delivery can fall under the Payment Services Act, so that design belongs to whoever runs the site, with a lawyer, not to a reusable module.

## Principles

- **One feature per module**, installable alone, with `requires` only where it truly needs another (most need `accounts`, some `pages` or `media`).
- **Hooks, not knowledge.** A module that others can attach to (reviews, reports, saved items) defines a small trait, like `PageHooks`, and other modules register with it. Reviews never know what an entry or a profile is.
- **Member content is untrusted.** Every block that takes input from members gets rate limits, size limits, sanitized Markdown, media checks, a report button and a moderation path from its first release, not later.
- **Privacy by default.** Profiles are opt-in, messages are visible only to their participants (staff read them only through a report), and every block implements `personal_data` and `forget`.
- **The usual bar.** Feature tests per rule, Japanese strings, docs under `docs/features/`, an entry in the examples module where it helps, AI tools where staff would use them, and business rules numbered like the rest.

## Step 0: search ready for a dedicated engine (done)

The framework already speaks Meilisearch, Typesense and Turbopuffer (`SEARCH_ENGINE`). What was missing was the setup around it, so it's now three settings and one command:

- `search:setup` creates the indexes with their settings (Meilisearch rejects filters until then) and fills an empty index from the database. It's safe on every deploy.
- A `meilisearch` Docker Compose profile runs the engine next to the app, with a `search-setup` step after migrations.
- `doctor` and Admin → System warn about a missing or short key in production, and a key sent over plain `http://` to a public address.
- It was tried against a real Meilisearch: the demo site's pages are found with typos (`welcom`, `abuot`).

Later in this plan, search learns facets (step 7).

## The blocks

### 1. `profiles`: public member pages

A member can turn on a public profile at `/people/{handle}`: display name, avatar (from their own uploads), a short bio, links, and when they joined. Off by default; the handle is unique per site and can't impersonate a staff name or a reserved path.

- Other modules add sections through a `ProfileHooks` trait (a member's reviews, their submissions, badges).
- Staff can hide a profile; hidden profiles answer 404.
- Useful for: communities, author pages, directories, anything where members are visible.
- Done for 2.3 ([Profiles](../features/profiles.md)): sections come through the kernel's `Module::profile_section` hook, and comments add the member's latest comments.

### 2. `reports`: one queue for everything members flag

A report button on anything a module registers as reportable (`Reportable` hook: comments, profiles, submissions, messages, reviews), with a reason and a note. Staff see one queue (Admin → Reports), resolve with an action the subject's module offers (hide, remove, warn, suspend the author) and the reporter hears the outcome.

- Built before the member-content blocks below, so each ships with reporting.
- Repeated reports by the same person on the same subject count once; reporting is rate limited.
- Comments are the first thing members can report: staff hide (mark as spam) or delete them from the queue.

### 3. `submissions`: members post entries

Staff choose which content types members may post (Admin → Content model → *type* → "Members can submit"). Members then create, edit and withdraw their own entries from their account: a draft, then "waiting for review" or live straight away, per type and per role. Uploads count against a per-member quota.

- Reuses content types, fields, Markdown and media, so a classified, an event, a job or a recipe is just a type.
- Moderation queue in the admin, with the reason a rejected entry gets back.
- Limits per member: entries per day, open entries, upload size and count.
- Useful for: classifieds, directories, event calendars, job boards, recipe sites.
- Done for 2.3 ([Submissions](../features/submissions.md), [plan](submissions.md)): the type's settings live in the module (so module types open too), an entry is an item of its type with the member as author, and approving saves it through the editor as the staff member. Types with fields the member form can't fill in (references, groups, money, places, addresses, hours) stay closed for now.

### 4. `conversations`: private messages

Two or more members talk in a thread, optionally about something (an entry, a profile) that the subject's module registers. Live through private channels, with unread counts, email notices for unread messages, block and mute, and the report button.

- Only participants can read a thread. Staff see a message only when it's reported.
- Links are marked `nofollow ugc`, images come from the sender's uploads only, and new accounts can be limited (no links, a few threads a day).
- Messages are deleted with the account; the other side sees "deleted member".
- Useful for: communities, support between members, contacting the poster of an entry.

### 5. `reviews`: ratings on anything

One rating (1 to 5) and an optional text per member per subject, on whatever registers as reviewable: entries, profiles. Averages and counts for lists, `AggregateRating` structured data for search engines, and moderation.

- Another module can mark a review "verified" through a hook (for example, a site's own booking module after a stay), so the core never decides what counts as a real customer.
- Authors can't review their own subjects; editing keeps the history.
- Useful for: directories, recipes, courses, rentals.

### 6. `saved`: favorites and saved searches

Members save entries and searches. A saved search can alert them, through notices and a daily email digest, when new entries match it.

- Alerts respect the member's notice choices and stop when the search no longer finds anything for 90 days.
- Useful for: job boards, real estate, events, classifieds.

### 7. Search facets

Filters and counts on list and search pages, from the fields a content type marks as facets (a choice, a number range, a tag), served by the dedicated engine's facets with a database fallback for small sites.

- Each content type with facets gets its own index, so its fields can be filterable without touching pages'.
- Useful for: any catalogue, from recipes (cuisine, time) to listings (category, price).

### 8. `payments`: taking a payment

Payments to the site itself: a one-off amount or a subscription, through a provider's hosted checkout (Stripe and PAY.JP drivers first), with verified webhooks, a payments list for staff, refunds and receipts.

- Card details never touch the site: hosted checkout only, so the site stays out of PCI scope.
- Webhooks check signatures and are idempotent; amounts come from the server, never the browser.
- Other modules ask for a payment through a hook and hear when it succeeds (a paid submission, a ticket, a donation).
- **Not** in this module: collecting money on behalf of members, splitting payments, payouts.

### 9. `memberships`: paid or free tiers

Tiers that give a role (and so permissions) for a period: free sign-up tiers, or paid ones through `payments`. Content can be limited to a tier.

- Renewals, grace periods, and what happens to a member's content when a tier ends are settings, not code.

### 10. A write API for apps

The api module is read-only today. [An API that can write](api-writes.md) plans how it gains write scopes, OAuth apps and integrations, configured in Admin → Settings → API and off until staff turn it on. Each block then adds its own endpoints and scopes, with the same rules as its pages and the same rate limits.

- Useful for: mobile apps, editorial tools, imports and integrations.

### 11. Trust signals

Optional checks members can pass (a verified phone number through an SMS provider, staff verification) shown as badges, and limits for new accounts that other blocks read (no links in the first week, fewer messages a day).

## Order

1. Step 0 (done), then 2.0 itself.
2. `reports` and `profiles` (2.3), so everything after them has reporting and a place to show members.
3. `submissions` (2.3), then `conversations`, `reviews` and trust signals, whose limits for new accounts matter most once members can message each other (2.4).
4. `saved` and search facets (2.4).
5. `payments`, then `memberships` (2.5).

The write API moved ahead of all of these: it's 2.1.

Each is one or more pull requests that leave main green, with the kernel-alone build included.

## What a marketplace adds on top

A site that wants to be a marketplace writes its own module (orders, holding funds through a provider's marketplace product, payouts, fees, shipping, disputes) using submissions for listings, conversations for questions, reviews after a sale, reports for trust and safety, saved searches for alerts, facets for browsing and payments where the site itself charges. Those decisions depend on the business and the law where it runs, which is why they aren't modules here.
