# Events

The `events` module is for things people can come to: a talk, a weekly run club, a fair. It works like FullCalendar with iCalendar Generator and Calendar Links. Events are pages of their own type, so they get revisions, translations, tags, search, the sitemap and approvals like any other content. The `calendar` module is a different thing: it plans when content is published.

## Adding an event

**Admin → Events** is the list and editor (the type's permissions: `events.view`, `events.create`, `events.edit`, `events.publish`, `events.delete`). Besides the title, body and tags, an event has:

| Field | |
| --- | --- |
| Starts | Date and time, required. The time on the clock where the event happens. |
| Ends | Date and time. Empty means it has no set end. |
| All day | The times are ignored, and the event covers whole days. |
| Time zone | Where the times are, from a list of about 60 zones. Empty means UTC. |
| Repeats | Every week or every month, on the start's weekday or day of the month. A monthly event on the 31st skips months without one. |
| Repeats until | The last day it can happen. Empty means two years ahead. |
| Dates it doesn't happen | One date per line (`2027-01-18`), or separated by commas: a cancelled week. |
| Place | Text, such as an address. |
| Online link | A link to join online. |
| Places | How many can come to each date. Empty means no limit. |
| Take sign-ups | Shows the sign-up form on the event's page. |

A repeating event has up to 500 dates. Times are kept to the minute.

## On the site

- **`/events`** lists what's coming, soonest first, with a repeating event at its next date. Events that are over are listed below. **Month** and **Week** show a calendar grid, Monday to Sunday, with arrows to move between periods. `?tag=music` shows one tag's events.
- **Each event's page** (`/events/{slug}`) shows its next date, the following ones, where it is, links to add it to Google Calendar, Outlook or any other calendar (an `.ics` file), and the sign-up form. Times show in the event's own time zone, which the page says. Search engines get `Event` structured data with the next date.
- **Feeds:** `/events.ics` is an iCalendar feed of every live event, which calendar apps can subscribe to (the **Subscribe** link on `/events`). `/events.ics?tag=music` holds one tag's events, and `/events.ics?event=12` one event. A repeating event is one entry with its repeat rule and skipped dates, so Google Calendar and Apple Calendar show it as a series.
- **`/events.json`** gives the next dates as JSON (`?tag=` and `?limit=`, up to 20), for the block below and your own pages.

### The upcoming events block

An `upcoming-events` block lists the next few events. Both lines are optional:

````markdown
```upcoming-events
tag: music
limit: 3
```
````

The page holds a link to `/events`, and the site's script fills in the dates when the page loads. Pages are built once for everyone, so the dates stay current without rebuilding them.

## Sign-ups

When an event takes sign-ups, its page asks for a name and an email, and the date when it repeats. The form uses the same spam guard as comments and contact forms.

- **Places:** each date has its own places. Once a date is full, people join its waiting list instead, and the form says so.
- **Emails:** a confirmation (a place, or the waiting list), with a link to cancel. When someone with a place cancels, the person waiting longest gets the place and an email. The day before, people with a place get a reminder (`events:send-reminders`, which runs every hour). Emails are in the language the person signed up in.
- **Signing up twice** with the same email for the same date changes nothing and sends that sign-up's email again, so the form never tells anyone else who has signed up.
- **Cancelling:** the link in each email opens a page with a **Cancel my sign-up** button.

Staff with `events.manage` see sign-ups under **Event sign-ups**, filtered by event and by place or waiting list, with each date in the event's time zone. They can cancel one (which moves the waiting list up and is written to the audit log) and export the list as Excel or CSV ([Exports](exports.md)).

## Settings

| Setting | Default | |
| --- | --- | --- |
| `EVENTS_ENABLED` | `true` | With `false`, events, `/events`, the feeds and sign-ups are gone. Events stay in the database. |

## How it's built

| Piece | Where |
| --- | --- |
| The type, its fields and finding events | `modules/events/src/events.rs` |
| Dates from a start, repeat and skipped dates | `modules/events/src/schedule.rs` |
| The iCalendar feed and calendar links | `modules/events/src/calendar.rs` |
| `/events`, the grid and `/events.json` | `modules/events/src/site.rs`, `resources/js/site/pages/events/Index.vue` |
| The event page's section, structured data and the block | `modules/events/src/pages.rs`, `resources/js/site/PageSection.vue`, `FooterItem.vue` |
| Sign-ups, emails and reminders | `modules/events/src/sign_ups.rs`, `mail.rs`, table `event_signups` |
| Admin | `modules/events/src/admin.rs`, `modules/events/resources/js/admin/pages/admin/events/Index.vue` |

The type is built with `.own_list()` and `.own_fields()`, so the pages module leaves `/events` and the event page's fields to this module ([Content types](../content-types.md#a-modules-own-type)). Its start and end use the `DateTime` field kind, a date and time without a zone, read in the event's time zone.

## Not yet

- A place on a map, once the `maps` module is built.
- Tickets and payments.
