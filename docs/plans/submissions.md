# Plan: the submissions module

Status: done, for 2.3 ([Submissions](../features/submissions.md)). Block 3 of [building blocks](building-blocks.md): members post entries
of a content type that staff open to them, such as classifieds, listings, events or recipes.

## What it does

Staff open a content type to members under **Admin → Submissions → Types**: whether entries wait for
review before they go live, and how many a member may start a day and have open at once. Members then
write entries under **Account → Submissions** (`/submissions`): a title, a short summary, a Markdown
body and the type's fields, with pictures they upload. An entry is a draft until its member sends it;
it then goes live, or waits in **Admin → Submissions** until staff approve it or send it back with a
reason. Members edit and withdraw their own entries; the member hears each decision by email.

An entry is an ordinary item of its type (a `pages` row with the member as author), so it has the
type's address, list, search, sitemap and editor. The module keeps the member's side (whose it is,
its state, the reason it was sent back) in its own `submissions` table, and per-type settings in
`submission_types`, so types declared in code (a module's) and types defined in the admin both work.

Approving publishes through the pages module's own save as the approving staff member, so it needs
their permission to publish that type, and keeps the pages module's checks, revision, audit and events.

## What members can fill in

A type is open to members only if all its fields are of kinds the member form handles: text, long
text, Markdown, number, toggle, date, date and time, choice, link and media (pictures). Types with
references, groups, money, places, addresses, phones, colours or hours are listed as not ready, with
the fields that stop them. Pictures in a member's entry must be the member's own uploads.

## Modules stay agnostic

The kernel's hooks carry everything: a member's live entries appear on their profile through
`Module::profile_section`, entries are reportable through `Module::reportable` ("Take it down"), and
nothing in the pages module knows about submissions.

## Rules

- **SUBMIT-1** Only types staff open take member entries; the member form, uploads and the list need
  a signed-in member with a confirmed address, not impersonated. Members see, edit and withdraw only
  their own entries.
- **SUBMIT-2** A type opens only when the member form handles every field it has.
- **SUBMIT-3** A title (≤255), a summary (≤500) and a body (≤20,000, Markdown, shown sanitised), and
  the type's fields checked as the editor checks them. Pictures must be the member's own.
- **SUBMIT-4** Limits per type: entries started a day (default 5) and open ones, drafts and waiting
  (default 10). Pictures: images of at most 5 MB, 20 a day and 200 in all per member. Saving is rate
  limited.
- **SUBMIT-5** Sending an entry of a type that needs review puts it in the queue; otherwise it goes
  live. Editing a live entry of a reviewed type takes it off the site until it's approved again, and
  an entry staff sent back waits for review when it's sent again, whatever its type.
- **SUBMIT-6** Staff with `submissions.manage` see the queue; approving needs permission to publish
  the type. Sending back needs a reason, which the member sees. Each decision is audited and the
  member is emailed.
- **SUBMIT-7** Entries can be reported; "Take it down" takes a live entry off the site, and it goes
  through review before it's live again.
- **SUBMIT-8** Entries and pictures are in the member's data export; deleting the account deletes
  them.

## Steps

1. Types settings, the member list and form, uploads, the queue, notices, reportable entries, the
   profile section, data export and forgetting, AI tools (`submissions_list`, `submissions_decide`),
   the showcase (recipes open to members), Japanese, docs.
