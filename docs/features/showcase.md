# Showcase mode

`SHOWCASE_MODE=true` turns the CMS into a demo of itself. It runs on made-up data, people can sign in and look at every screen, and nothing they do is saved. Use it for a public demo server, or to show the admin to someone without giving them your site.

## Running it

```sh
SHOWCASE_MODE=true crustalis
```

On start the binary:

- forces its own settings, whatever `.env` or the environment says: SQLite in a temporary file (`crustalis-showcase.sqlite` in the system's temp folder), one process serving both the site and `/admin` (`APP_ROLE=all`), the sync queue, the database cache and sessions, mail and broadcasts to the log, the database search, public media, no registration, no staff 2FA, no breach check, no Turnstile and no error reporting. So a showcase never reaches a real database or sends real mail;
- deletes that file, runs the migrations and the `showcase` seeder, and prints where the data is.

Every start begins from the same data.

## What's in it

The demo seeder's accounts and every module's demo content, and on top of them: about twenty people (two suspended), audit log entries, and whatever each installed module adds through its `showcase` hook. The pages module adds eight tagged posts with Japanese translations and saved versions, and a post scheduled for later ([seeding.rs](../../modules/pages/src/seeding.rs)). The comments module adds approved, waiting and spam comments with a reply, and the reports module reports two of them, so Admin → Reports has a queue; the profiles module gives three members public profiles, one of them findable by search engines; the contact module adds messages to the inbox, some read.

The sign-in page lists the demo accounts (admin, editor and writer) with their shared password; a button fills in the form. The password is shared only in showcase mode, never on a real site.

## What's refused

Anything other than `GET`, `HEAD` and `OPTIONS` is refused, except signing in and out, confirming the password, stopping an impersonation, the cookie banner, changing the language or the site, Markdown previews, content checks, live validation and page locks. A form in the admin goes back with the notice "This is a showcase: changes are turned off."; anything else gets a `403` with that message as JSON. Every admin page shows a notice that changes aren't saved.

## For module authors

Implement `SeedHooks::showcase` to fill your module's tables with fake data. It runs once, after the kernel's showcase data, so the posts and people are there to refer to. Use `@example.test` addresses.

## Settings

| Variable | Default | |
| --- | --- | --- |
| `SHOWCASE_MODE` | `false` | Run as a showcase. |
