# Plan: the reports module

Status: steps 1 and 2 done, for 2.3 ([guide](../features/reports.md)). Block 2 of [building blocks](building-blocks.md): one queue for everything
members flag, built first so that every member-content block after it (profiles, submissions,
conversations, reviews) ships with a report button and a moderation path.

## What it does

A signed-in member reports something they can see on the site (a comment today; a profile, an entry,
a message or a review later) with a reason and an optional note. Staff with `reports.manage` see one
queue under **Admin → Reports**: each subject once, with how many people reported it and why. They
resolve it with an action the subject's module offers (hide a comment, remove it), with "No action",
or by suspending the author, and every reporter hears the outcome.

## Modules stay agnostic

As with the sitemap, the subject's module doesn't depend on the reports module. The kernel holds a
small hook, `Module::reportable()`, returning a `&dyn Reportable`:

- `kinds()`: what the module lets members report, such as `comment`, with a title for staff.
- `subject(kind, id, reporter)`: what staff see (a title, an excerpt, a link, the author), or `None`
  when it's gone or the reporter can't see it, which refuses the report.
- `actions(kind)` and `act(kind, id, action, staff)`: what staff may do about it, done by the module
  itself, so it stays the only code that changes its rows.

The site's report button is a shared component (`ReportButton.vue`) that shows only while the
reports module is running and someone is signed in. A module puts it next to its content; without
the reports module the button isn't there and nothing else changes.

## Rules

- **REPORT-1** Only signed-in members with a confirmed address may report, and only what they can see.
  A report of something that's gone, hidden from them, or of a kind no running module offers is
  refused with `404`.
- **REPORT-2** One report per person per subject: reporting again changes nothing and looks the same.
- **REPORT-3** Reporting is rate limited (10 an hour per person), and the note is plain text of at
  most 1,000 characters.
- **REPORT-4** Members can't report their own content.
- **REPORT-5** Staff need `reports.manage` and see reports of their site only. Resolving runs the
  chosen action through the subject's module, closes every open report of the subject, records it in
  the audit log, and sends each reporter a notice with the outcome, never with who resolved it.
- **REPORT-6** "Suspend the author" needs `users.manage` too and the password confirmed (sudo mode), never suspends staff or the person
  resolving, and also hides the subject when its module offers "hide".
- **REPORT-7** A reporter's reports are in their data export; deleting their account deletes them.
  The reported member never learns who reported them.

## Steps

1. The kernel hook and the module: table, report endpoint, queue, resolving, notices, audit log, data
   export, AI tools (`reports_list`, `reports_resolve`), Japanese, docs.
2. Comments become reportable: hide (mark as spam) and remove.
3. Each later block registers its own kinds as it lands (profiles, submissions, …).
