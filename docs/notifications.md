# Notifications

The kernel and modules tell people about things that happened: a change waits for review, a comment
needs moderating, a password changed. Each of these is a **notice**. The `notifications` module
delivers them:

- **In the admin**, for staff: a bell in the top bar with the unread count, which updates live, and
  Admin → Notifications with the full list.
- **By email**, for anyone, staff or customer, in their own language.
- **In chat**, for staff who add an incoming-webhook address of their own: Slack, Microsoft Teams,
  Discord, or any other address that takes JSON.
- **In the browser**, with the `web_push` module, on each browser a staff member switches on from
  the top bar ([Browser notifications](features/web-push.md)).
- **By text message**, with the `sms` module, to staff who checked their phone number
  ([Text messages](features/sms.md)).

Each person chooses, per kind of notice, whether they get it in the admin, by email, both or
neither, at the bottom of Admin → Notifications. Security notices about someone's own account
(password changed, two-factor sign-in turned off) always email; that box can't be cleared.

People who'd rather not get one email per notice switch on **One email a day** there: their emails
wait in `notification_digest_items` and `notifications:digest` sends them as one email each morning
(`NOTIFICATIONS_DIGEST_AT`). Security notices still email straight away, notices in the admin still
arrive at once, and kinds whose module emails for itself (new comments to moderate) aren't
collected.

### Chat

On Admin → Notifications, under **Chat**, a person pastes an incoming-webhook address; a **Chat**
column then appears in their choices, with nothing ticked. Ticked kinds are posted from the queue
(`PostToChat`, four tries), in the reader's language:

| Address | Sent as |
| --- | --- |
| `hooks.slack.com` | Slack's `{ "text" }`, with a link to open it |
| `*.webhook.office.com`, `*.logic.azure.com`, `*.powerplatform.com` (Teams connectors and workflows) | An Adaptive Card with an **Open** button |
| `discord.com/api/webhooks/…` | Discord's `{ "content" }`, mentions switched off |
| Anything else | `{ "kind", "text", "url", "sent_at" }` |

The address is a secret (anyone who has it can post to that chat), so it's stored encrypted and the
page shows only its host and the last answer. Like outgoing webhooks, it must be `https://` and may
not point at this machine or a private network, and redirects aren't followed.

### Browser

With the `web_push` module and its keys set, a **Browser** column joins the choices. Until a person
ticks or clears its boxes, it follows **In the admin**: a browser switched on with the button in the
top bar shows what the bell does. Only the kinds ticked there are pushed, to every browser the
person has switched on ([Browser notifications](features/web-push.md)). Code asks
`notices::wants(user, kind, Channel::Push)`, which answers the same way.

### Text message

With the `sms` module, a person who checked their phone number gets a **Text message** column, with
nothing ticked: each text costs money, so no kind is on until they choose it. The notice's text goes
to their number, prefixed with the site's name, within the site's [monthly limit](features/sms.md#the-monthly-limit).
Code asks `notices::wants(user, kind, Channel::Sms)`.

Without the module (`NOTIFICATIONS_ENABLED=false`, or `npm run module:remove notifications`), notices
are sent into the void: nothing breaks, nobody is told. Modules that email for themselves, such as
comments, keep emailing as before.

## What sends notices

| Kind | Who gets it | By default | Sent by |
| --- | --- | --- | --- |
| `pages.change_proposed` | Staff who may publish that content type | admin and email | the kernel, when someone proposes a change to a live page |
| `pages.change_reviewed` | Whoever proposed the change | admin and email | the kernel, when a publisher approves or turns down their change (not when they withdraw it themselves) |
| `pages.went_live` | The page's author | admin | the kernel, when a scheduled page goes live |
| `account.password_changed` | The account's owner | email (always) | the kernel |
| `account.two_factor_disabled` | The account's owner | email (always) | the kernel, when they or an administrator turn it off |
| `system.update_available` | Staff with `system.manage` | admin and email | the kernel's daily update check, once per newer release ([Versions and upgrading](upgrading.md#knowing-when-theres-a-release)) |
| `comments.on_mine` | The post's author | admin | `comments`, when a comment shows on their post (straight away, or once a moderator approves it) |
| `comments.new` | Staff who moderate comments | admin and email (the comments module's own email) | `comments` |
| `reports.new` | Staff who resolve reports | admin | `reports`, when something not already waiting is reported |
| `reports.resolved` | Everyone who reported the thing | admin and email | `reports`, with what staff did, never who |
| `profiles.visibility` | The profile's member | admin and email | `profiles`, when staff hide or show their profile |
| `contact.message` | Staff who read the inbox | admin | `contact` and `forms` (the site's contact address is still emailed) |
| `link_checker.broken` | Staff who edit pages | admin and email | `link_checker`, when a check finds more broken links than before |

Whoever caused a notice doesn't get it: you aren't told about your own proposed change. Suspended
accounts get nothing.

## Settings

| Variable | Default | |
| --- | --- | --- |
| `NOTIFICATIONS_ENABLED` | `true` | Deliver notices and serve Admin → Notifications. |
| `NOTIFICATIONS_KEEP_DAYS` | `90` | Read notifications older than this are deleted; unread ones after a year. |
| `NOTIFICATIONS_DIGEST_AT` | `0 8 * * *` | When the daily digest is sent (cron, in the app's time zone); `off` stops it. |

`notifications:prune` deletes them, on the kernel's `SCHEDULE_PRUNE` schedule. Notifications are in
a person's data export and are deleted with their account.

The bell updates live when Reverb is set up ([Realtime](realtime.md)); without it, it updates on the
next page load.

## Sending a notice from a module

Declare the kinds your module sends with the `notices` hook, so they appear in everyone's choices,
and send them with `cms_kernel::notices::send`:

```rust
use cms_kernel::notices::{self, Audience, Channel, Kind, Notice};

pub const ORDER_PLACED: &str = "shop.order_placed";

const NOTICES: &[Kind] = &[
    // Shown in the choices table, translated through the admin's catalog.
    Kind::new(ORDER_PLACED, "A new order"),
];

impl Module for Shop {
    fn notices(&self) -> &'static [Kind] {
        NOTICES
    }
    // …
}

async fn placed(order: &Order) {
    notices::send(
        Notice::new(ORDER_PLACED, Audience::Permission(VIEW_ORDERS), "Order :number from :name")
            .with("number", order.number.to_string())
            .with("name", &order.name)
            .link(format!("/admin/orders/{}", order.id))
            .by(order.user_id),
    )
    .await;
}
```

- **The message** is English with `:placeholders`, and goes in your module's `lang/<locale>/server.json`
  like any server string. It's translated for each reader when it's shown or emailed, so keep it a
  constant: put names and numbers in `with`.
- **`Audience::User(id)`** sends to one person; **`Audience::Permission(p)`** to every staff member
  who has `p`.
- **`link`** is an address in the admin or on the site, starting with `/`. Opening the notification
  marks it read and goes there; emails get a button to it.
- **`by`** is whoever caused it, who is left out.
- `send` never fails the caller: a problem delivering is logged.

### Kind options

```rust
Kind::new(KEY, "Label")                       // admin and email by default
    .defaults(&[Channel::InApp])              // only in the admin unless someone opts in to email
                                              // (chat is never on by default)
    .required(&[Channel::Mail])               // always emailed; the box can't be cleared
    .own_mail()                               // your module sends its own email (see below)
```

### Sending your own email

If your email needs more than a sentence and a button (the comments module puts the comment itself
in it), mark the kind `own_mail()`. The notice then only goes to the admin, and you email whoever
wants it:

```rust
for moderator in notices::recipients(&Audience::Permission(MODERATE), comment.user_id).await? {
    if notices::wants(&moderator, NEW_COMMENT, Channel::Mail).await? {
        mail::to(moderator.email.as_str()).queue(NewCommentEmail { /* … */ }).await?;
    }
}
```

`wants` answers each person's choice, the kind's default when they haven't chosen, and `true` for a
required channel. Without the notifications module, it's the kind's default.

## Listening for notices

A notice is an event (`cms_kernel::notices::Notice`), so a module can listen for it too, for example
to post to a chat service:

```rust
#[listener]
async fn to_slack(Event(notice): Event<Notice>) -> laravel::Result<()> {
    if notice.kind == notices::CHANGE_PROPOSED {
        post_to_slack(&notice.text("en")).await?;
    }
    Ok(())
}
```

## In the admin

The bell is the module's `resources/js/admin/HeaderItem.vue`. Any module can add an item to the top
bar the same way: the admin loads each installed module's `HeaderItem.vue` and shows it before the
site and language switchers. It gets no props; read what it needs from the shared
`modules.<name>` props.

The bell listens on the private channel `notifications.{user id}` for `NotificationsChanged`
(`{ user_id, unread }`), which only that person may join.
