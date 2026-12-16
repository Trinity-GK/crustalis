# Click paths

The `clicks` module records the pages each visitor opens and what they click on the public site, and shows each visitor's path through the site that day under **Admin → Clicks**. Like [analytics](analytics.md), it uses no cookies or third parties and keeps nothing that identifies anyone, so it's designed to need no consent banner.

## In the admin

Open **Admin → Clicks**. You need the **View visitors' pages and clicks** permission (`clicks.view`); grant it in **Admin → Roles**. Admins hold it already.

- **Choose a day** in the list at the top. Today is shown first.
- The three numbers are the day's **Visitors**, **Pages opened** and **Clicks**.
- **Visitors** lists everyone recorded that day by a six-character code, with when they arrived, when they were last seen, how long they stayed and how many pages and clicks they made. The most recently active come first.
- **Most clicked** lists the day's ten most clicked links and buttons, with the page they were on and where they lead.
- Press **Path** (or a visitor's code) to see their **timeline**: each page they opened in order, with the time, and under it everything they clicked there: the link's or button's words, what it was (like `nav › a` or `main › button#subscribe`) and where it led.

**Pause recording.** Open **Admin → Settings**, choose **Clicks** under **Module settings**, untick **Record pages and clicks** and press **Save settings**. Tick it again to resume.

## What's kept, and what isn't

Each event keeps the day, the visitor's code, whether it was a page or a click, and the page's path without its query (`/pricing`, never `/pricing?email=…`). A click also keeps:

- **what was clicked**, as the nearest page area and tag name, with an id if it has one: `header › a`, `main › button#subscribe`;
- **its words**: a link's or button's text, its `aria-label` or `title`, or its `data-goal` name, up to 80 characters. Words that look like an email address or a long number (a phone or order number) are left out;
- **where a link goes**: a path on the site, or only the host of another site (`shop.example.com`).

Never kept: cookies or anything else stored in the browser, IP addresses, browser strings, accounts, the query string, and anything typed into a form.

**The visitor's code** is made on the server from the IP address, browser string and site, hashed with a secret that's new every day and kept only in the cache for two days, then hashed again for this module. The same visitor has the same code all day and a new one tomorrow, and nobody, the site's staff included, can link one day's code to the next or back to the person. So a timeline is one visitor's path within one day, never across days.

**Not recorded at all:**

- people who are signed in (the site knows who they are, so their clicks aren't anonymous), staff included;
- browsers that send [Global Privacy Control](https://globalprivacycontrol.org) or Do Not Track;
- bots and crawlers;
- account screens (`/settings`, sign-in and sign-up, password resets), previews and secret links.

Events older than `CLICKS_RETENTION_DAYS` (30 by default) are deleted by `clicks:prune`, which runs with the other clean-ups at `SCHEDULE_PRUNE`.

This follows the common approach of cookieless analytics: nothing is read from or stored on the visitor's device, and nothing kept identifies a person. Whether a site needs a notice or consent is for its owner to decide with their own legal advice; mentioning the module in the site's privacy policy is good practice either way.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `CLICKS_ENABLED` | `true` | Switch the module off: nothing is recorded and Admin → Clicks is gone |
| `CLICKS_RETENTION_DAYS` | `30` | Days events are kept |
| **Record pages and clicks** (Admin → Settings → Clicks) | on | Staff can pause recording without a deploy |

Remove it with `npm run module:remove clicks`. Its table, `click_events`, stays.

## For developers

The site's script (`modules/clicks/resources/js/site/FooterItem.vue`) listens for clicks and Inertia visits, queues them and posts them in batches with `navigator.sendBeacon` to `POST /clicks` every five seconds, after 20 events, and when the page is hidden. Each event carries how many milliseconds before the beacon it happened, so the server keeps the right order and time. `POST /clicks` takes at most 50 events, answers `204` whether or not it kept them, and is limited to 120 beacons a minute per visitor.

A click on something inside a link, button, `summary`, `label`, form control or anything with a `role` of a control or `data-goal` counts as a click on that element. To give a button a stable name in the admin, add `data-goal="subscribe"`; to give it a stable descriptor, give it an `id`.

```sh
cargo run -- clicks:prune   # delete events older than CLICKS_RETENTION_DAYS
```

In Rust, `app::modules::clicks::models::ClickEvent` has `timeline(day, visitor)`, `visitors(day, page, per_page)`, `counts(day)` and `top_elements(day, limit)` for the current site.

## Limits and gotchas

- A visitor who changes network (Wi-Fi to mobile data) or browser during the day gets a new code, so their path is split in two. People behind one shared address with the same browser (an office) can share a code.
- Times and days are in UTC: a visitor's day ends at midnight UTC.
- The script runs only in browsers with JavaScript; a page opened without it isn't recorded.
