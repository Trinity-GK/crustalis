# Reports

Members flag what shouldn't be on the site, and staff deal with it in one place. The **reports** module adds a **Report** link next to what modules let members report (comments, for now), and **Admin → Reports**, a queue that shows each reported thing once with how many people reported it and why. Staff resolve it with what the thing's own module offers (hide a comment, delete it), leave it as it is, or suspend its author, and everyone who reported it hears the outcome.

## On the site

Signed-in members with a confirmed email address see **Report** under each approved comment. It opens a short form in place:

- **What is wrong with it?**: Spam or advertising, Harassment or hate, Someone's private information, Something illegal, or Something else;
- **Anything staff should know** (optional, up to 1,000 characters).

After **Send report** the link reads "Reported. Thanks." Reporting the same thing again changes nothing. Members can't report what they wrote themselves, and the person they report never learns who reported them. Each member may send 10 reports an hour.

Guests don't see the link. Without the reports module, or with it switched off, it isn't there at all.

## In the admin

**Admin → Reports** (permission `reports.manage`; admins hold it, other roles get it in **Admin → Roles**) has two tabs:

- **Open**: one card per reported thing, most reported first, with its kind, title, text and author, how many reported it and for which reasons, their notes (never their names), and a link to see it on the site.
- **Resolved**: what was resolved, latest first, with what staff did.

Each open card offers:

| Button | Effect |
| --- | --- |
| The module's actions | For a comment, **Hide it (mark as spam)** moves it to the comments queue's Spam tab; **Delete it** deletes it and its replies. |
| **Suspend the author** | Shown to staff who also hold `users.manage`, when the thing has an author with an account. Asks for your password first, as **Admin → Users** does ([Sudo mode](sudo-mode.md)), then suspends the account and hides the thing. Staff accounts, on this site or any other, can't be suspended from here, nor can anyone with as many permissions as you. |
| **Leave it** | Closes the reports and changes nothing. |

Resolving closes every open report of that thing, records it in the [audit log](audit-log.md) (`report.resolved`, with the action), and sends each reporter a notice (by email by default, with the [notifications](../notifications.md) module), saying what happened, never who did it. Something someone else reports after it was resolved comes back as open; the same person's report of it is taken once.

Staff who may resolve reports get an in-app notice ("New report: …") with each new reported thing; they choose other channels in their notification settings. Each site of a [multi-site](multi-site.md) install has its own queue.

## For AI assistants

With `reports.manage`, an assistant can read the open queue with `reports_list` and resolve a thing with `reports_resolve` (its key from the list and one of the actions offered), through the same checks as the screen. Suspending an author isn't among them: it asks for a person's password, so it's done on the screen. See [AI assistants](../ai-assistants.md).

## Settings

| Setting | Effect |
| --- | --- |
| `REPORTS_ENABLED` | `true`. Off, the **Report** links go, `/reports` and **Admin → Reports** answer `404`, and the reports already sent are kept |

## For developers

A module lets members report its content through the kernel's `Module::reportable` hook and never depends on the reports module. From the comments module ([modules/comments/src/reports.rs](../../modules/comments/src/reports.rs)):

```rust
use cms_kernel::modules::reportable::HIDE;
use cms_kernel::modules::{ReportAction, ReportKind, Reportable, Subject, SubjectFuture, Task};

const KINDS: &[ReportKind] = &[ReportKind { key: "comment", title: "Comment" }];
const ACTIONS: &[ReportAction] = &[
    ReportAction { key: HIDE, title: "Hide it (mark as spam)" },
    ReportAction { key: "remove", title: "Delete it" },
];

impl Reportable for Comments {
    fn kinds(&self) -> &'static [ReportKind] { KINDS }
    fn subject<'a>(&'a self, kind: &'a str, id: u64, reporter: Option<&'a User>) -> SubjectFuture<'a> { … }
    fn actions(&self, _kind: &str) -> &'static [ReportAction] { ACTIONS }
    fn act<'a>(&'a self, kind: &'a str, id: u64, action: &'a str, staff: &'a User) -> Task<'a> { … }
}

// In `impl Module`:
fn reportable(&self) -> Option<&'static dyn Reportable> {
    Some(&reports::Comments)
}
```

| Method | Answers |
| --- | --- |
| `kinds()` | What members may report, each with a key and the title staff see (English, translated on the screen). |
| `subject(kind, id, reporter)` | The thing on the current site: a title, its text, a link, and its author's account id, or `None` when it's gone. With a `reporter`, also `None` when that member can't see it, which refuses the report with `404`. Staff calls pass `None`. |
| `actions(kind)` | What staff may do about it. Name one `HIDE` (`"hide"`) and **Suspend the author** hides it too. |
| `act(kind, id, action, staff)` | Does it, as the module's own staff screens would: check, change, audit. Only actions from `actions(kind)` reach it. |

On the site, put the shared button next to the content; it shows only while the reports module runs and someone is signed in:

```vue
<ReportButton module="comments" kind="comment" :subject-id="comment.id" />
```

It's [resources/js/site/components/ReportButton.vue](../../resources/js/site/components/ReportButton.vue), and posts to `/reports`. A link to the thing can end in `#…` to point at it on its page; comments have `id="comment-12"`.

## Limits and gotchas

- The queue shows the 200 most reported things of the latest 5,000 reports.
- A thing that's gone (deleted elsewhere) still shows with its reports, as "No longer there", so staff can close them with **Leave it**.
- Notes are plain text, shown as written; links in them aren't clickable.
- Members can't report while staff view the site as them ([signing in as a customer](users.md)).
- The reported member isn't told they were reported. Suspending them works as in **Admin → Users**: they're signed out and can't sign in until staff lift it.

## See also

- The reports rules in [Business rules](../business-rules.md#reports)
- [Comments](comments.md), [Notifications](../notifications.md), [Modules → Rust half](../modules.md#the-rust-half)
- [modules/reports/src/site.rs](../../modules/reports/src/site.rs), [modules/reports/src/admin.rs](../../modules/reports/src/admin.rs), [src/modules/reportable.rs](../../src/modules/reportable.rs)
