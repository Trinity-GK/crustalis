# Text messages

The `sms` module sends text messages, like Laravel's Vonage channel or the Twilio SDK. It adds three things:

- **For staff:** their notices by text, as a **Text message** column next to email and chat in their [notification choices](../notifications.md#text-message), once they've checked their number.
- **For other modules:** texts they ask for, such as the [bookings](bookings.md) reminder the day before.
- **A spending limit:** each text costs money, so a site sends at most so many a month.

Texts aren't offered for signing in. A code by text is weaker than the authenticator app and passkeys the CMS already has.

## Setting it up

Choose who carries the texts in `.env`, and the number they come from:

```dotenv
# laravel (the framework's own sender, SMS_SENDER), twilio or vonage
SMS_PROVIDER=twilio
SMS_FROM=+15555550100

TWILIO_ACCOUNT_SID=AC…
TWILIO_AUTH_TOKEN=…

# or
VONAGE_API_KEY=…
VONAGE_API_SECRET=…
```

With `SMS_PROVIDER=laravel` (the default), the framework's [SMS](https://laravel.com/rust/docs/sms) sends them: Telnyx with `SMS_SENDER=telnyx` and its keys, or the log with `SMS_SENDER=log`. The log records each text's number but not its words, so a code can't be read from it: check a number against a real sender. Twilio and Vonage are called from the queue (`Deliver`, with the text encrypted while it waits). Missing keys or an empty `SMS_FROM` show as errors in Admin → System and `doctor`.

## The monthly limit

**Admin → Settings → Sms → Texts a month** (100 by default) counts the texts a site sent in the calendar month, in UTC. Past it, texts are held back rather than sent, and the site's admins (**Manage settings**) get one notice, **Text messages stopped at the monthly limit**, the first time it happens that month. `0` sends none.

**Admin → Text messages**, for staff with the new **See the site’s text messages** permission (`sms.manage`), shows the count against the limit and this month's texts: when, what for, the number's last three digits, and whether each was sent or held back. The text itself and the rest of the number aren't kept.

## Your phone number

Anyone with admin access adds their own number at `/admin/sms/phone`, linked from Admin → Notifications:

1. They type the number with its country code. It's saved in international form (`+31612345678`) and a six-digit code is texted to it.
2. They type the code. It works for 15 minutes and five tries; after that they save the number again for a new one. Only a keyed hash of the code is stored.
3. Checked, the number gets a **Text message** column in their notification choices, with nothing ticked.

Saving a number is limited to three a minute, and checking a code to ten. A different number has to be checked again; removing it stops every text.

## For other modules

A module that wants to send a text goes through the kernel, so it works without depending on this module:

```rust
use cms_kernel::support::texts::{self, Outcome, Text};

if texts::available() {
    // offer a phone field
}

match texts::send(Text::new(number, body, "bookings.reminder").for_user(user.id)).await? {
    Outcome::Queued => {}       // on its way, and counted
    Outcome::LimitReached => {} // held back: the site's month is used up
    Outcome::Unavailable => {}  // no module sends texts, or it's switched off
}
```

`texts::normalize(typed)` turns what someone typed into international form, or `None` when it isn't a number with its country code. The purpose (`bookings.reminder`) is what Admin → Text messages shows.

Bookings uses this: while texts can be sent, its form asks for an optional mobile number, and the reminder the day before goes by text as well as by email, with the link to move or cancel.

## Privacy

A person's number, when it was checked and how many texts were sent to them are in their data export. Deleting the account deletes the number; the texts stay in the count without the person.

## Switching it off

`SMS_ENABLED=false` sends nothing, removes the Text message column and Admin → Text messages (`404`), and bookings stops asking for a number. `npm run module:remove sms` takes it out.
