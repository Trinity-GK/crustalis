# Bookings

The `bookings` module lets visitors book a time: a consultation, a room, a table, a lesson. It works like a Cal.com embed or a Filament calendar, built from the site's own [opening hours](content-types.md#phone-numbers-money-addresses-and-opening-hours):

- **Services** are what people book, each with a length, a gap kept free between bookings, the times it can be booked and its closed days, how far ahead and how soon before it can be booked, and its time zone.
- **Visitors** pick a free time, shown in their own time zone, and book with a name and email address (filled in when they're signed in). They get an email with a calendar file and a link to move or cancel, and a reminder the day before.
- **Staff** see the week's bookings in the admin, book by hand for someone who called, confirm bookings when a service asks for that, cancel, and follow every booking in their calendar app through a private feed.

There is no payment. Two-way sync with Google or Microsoft calendars is left for later.

## Services

**Admin → Bookings → Services** lists them; **Add service** opens the form:

| Field | |
| --- | --- |
| Name, address, description | Shown on `/bookings` and the service's page, `/bookings/{address}`. The address is lowercase letters, digits and dashes. |
| Length | 5 minutes to a day. |
| Gap between bookings | Kept free before and after each booking. |
| Bookable up to (days ahead) | 1 to 365 days. |
| Notice needed | How long before a time it can still be booked; `0` up to the start. |
| Time zone | The service's clock: its hours, the admin's week and emails use it. |
| Times it can be booked | The opening-hours field, one or more spans a day. **Dates that differ** change single days; a date without times is closed. Spans that end before they start go on past midnight. |
| Staff confirm each booking | Bookings hold their time but count once staff confirm them. The visitor's first email says so, and another follows when it's confirmed. |
| Open for bookings | Switched off, the service and its page are gone from the site; its bookings stay. |

Slots start at each opening and then every length plus gap, while a booking still fits before closing. A slot is free when it's later than the notice, within the days ahead, and clear of every booking with the gap on both sides. Removing a service removes its bookings without emailing anyone, so the screen asks first and suggests switching it off instead.

## Booking

`/bookings` lists the open services. A service's page shows a week of free times at a time, with **Earlier** and **Later**, grouped by day. The server sends the times in UTC; the page draws them on the service's clock at first and then, in the browser, in the visitor's own time zone, which it names under the times.

The form asks for a name, an email address and optional notes, with the [honeypot](../business-rules.md#forms) against bots. When the time has gone in the meantime, the form says so and shows the times still free. A booking redirects to its own page, `/bookings/manage/{token}`, the address in every email.

The emails (booked, requested, confirmed, moved, cancelled, reminder) are in the booking's language, show the time on the service's clock, and carry `booking.ics`:

- A new or moved booking is an invitation (`METHOD:REQUEST`) with the same `UID` each time and a higher `SEQUENCE` after each move, so calendar apps replace the old entry rather than add a second.
- A cancelled booking sends `METHOD:CANCEL`, which takes it out of the calendar.

On the booking's page, the visitor sees it in their own time zone, can move it to another free time, or cancel it, until it starts. A cancelled booking frees its time at once.

`bookings:send-reminders` runs every hour and emails each confirmed booking once, in the day before it starts. Moving a booking sends its reminder again for the new time. With the [sms](sms.md) module, the booking form (and the staff form) also asks for an optional mobile number, and a booking with one gets the reminder by text too.

## For staff

**Admin → Bookings** shows a week, Monday to Sunday, each booking at its service's local time with its name, email, notes and state. A notice counts the bookings waiting to be confirmed and links to the week of the first. Each booking has **Confirm** (when waiting) and **Cancel**, which emails the person.

**Book by hand** takes a service, a date and time on the service's clock, and the person's details. Staff may choose any time clear of other bookings, not only a slot, and choose whether to email the booking. It counts at once.

**In your calendar app** gives a private address, `/bookings/calendar.ics?k=…`, signed with the app key, with the site's bookings from the last 30 days onwards. Anyone with the address can read them, so it's for staff only. Rotating `APP_KEY` keeps it working through `APP_PREVIOUS_KEYS`; removing the old key from those changes the address. When someone who had the address shouldn't read bookings any more, **Make a new address** gives the site a new one; calendars subscribed to the old one stop getting bookings at once.

Making, confirming and cancelling bookings and changing services are written to the audit log. The screens need **Manage bookings** (`bookings.manage`; admins have it).

## Two people, one slot

Taking a time checks that it's still free inside a transaction, and a unique index on the service and the time a booking holds (empty once cancelled) stops a second booking even if two requests pass the check together. The one that loses is told the time has just been taken.

## Privacy

Bookings made while signed in, or with the account's email address, are in the account's data export (Settings → Your data) and are deleted with the account.

## Settings

| Setting | Default | |
| --- | --- | --- |
| `BOOKINGS_ENABLED` | `true` | With `false`, `/bookings` and the admin screens are 404 and no reminders go out. Bookings stay in the database. |

Booking, moving and cancelling allow 10 requests a minute per visitor, and the feed 30.

Tables: `booking_services` and `bookings`. Removed with `npm run module:remove bookings`, which leaves them.
