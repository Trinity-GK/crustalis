# Business rules

Each rule has an ID. The test that enforces it is named after the ID (`page_3_…`, `two_fa_4_…`), so
`grep -rn "page_3" tests/` finds the proof. Rules marked *(design)* describe how the code is built and are
checked in review instead of by a test; every other rule without a test is a bug in this document.

Run them all with `cargo test` (on Windows, `cargo test --target-dir target/test` while `npm run dev` is running).

## Roles and permissions

| Role | Public site | Own account | Pages (admin) | Users (admin) |
| --- | --- | --- | --- | --- |
| Guest | Read published pages | Register\*, log in, reset password | – | – |
| `user` | Read published pages | Profile, password, 2FA | – | – |
| `editor` | Read all pages, incl. drafts | Profile, password, 2FA | Create, edit, publish, delete | – |
| `admin` | Read all pages, incl. drafts | Profile, password, 2FA | Create, edit, publish, delete | Create, edit, suspend, delete |

\* Only while `REGISTRATION_ENABLED=true`.

- **ROLE-1** *(design)* Permissions are enforced on the server for every request. Hiding a button is never the check.
- **ROLE-2** A regular user gets `403` on every `/admin` route.
- **ROLE-3** An editor can reach page management, but gets `403` on every `/admin/users` route, including writes.
- **ROLE-4** Only admins can create users, change roles, suspend, or delete users.
- **ROLE-5** Roles are never taken from public input: sign-up always creates a `user`, even if the request sends `role`.

## Accounts and authentication

- **AUTH-1** Guests visiting a protected page are redirected to `/login`, then back to that page after logging in.
- **AUTH-2** Wrong credentials get one generic message, whether or not the email exists.
- **AUTH-3** After 5 failed logins for the same email and IP within a minute, further attempts get `429`, even with the right password.
- **AUTH-4** Passwords need at least 12 characters, with upper case, lower case and a number.
- **AUTH-5** Emails are stored lower-case, and an email can belong to only one account.
- **AUTH-6** Changing your email, name or password requires your current password.
- **AUTH-7** Changing a password signs out every other session of that user.
- **AUTH-8** A suspended user can't log in, and any session they already have ends on their next request.
- **AUTH-9** With `REGISTRATION_ENABLED=false`, `/register` returns `404`. Admins can still create users.
- **AUTH-10** The forgot-password response is identical whether or not the email exists.

## Two-factor authentication (TOTP)

- **2FA-1** Any user can enable 2FA. Enabling requires the current password, and 2FA stays off until the user confirms a code from their app.
- **2FA-2** When 2FA is on, a correct password doesn't log you in. It starts a challenge that expires after 5 minutes.
- **2FA-3** The challenge accepts a 6-digit code from the current 30-second window, or one window either side to allow for clock drift.
- **2FA-4** Each code works once. Replaying a code that was already accepted fails, even inside its time window.
- **2FA-5** 8 single-use recovery codes are issued on confirmation. Using one removes it.
- **2FA-6** Challenge attempts are throttled: 5 failures lock that challenge for a minute.
- **2FA-7** Disabling 2FA or regenerating recovery codes requires the current password.
- **2FA-8** Secrets and recovery codes are stored encrypted and never appear in page props or JSON, except recovery codes shown once right after they're generated.
- **2FA-9** When `REQUIRE_STAFF_2FA=true` (the default), editors and admins without 2FA confirmed are sent to the 2FA setup page instead of the admin panel.
- **2FA-10** An admin can reset another user's 2FA, for example after a lost phone. Admins can't reset their own.

## Pages (content)

- **PAGE-1** A page has a title (≤255), a unique slug (≤255, `a-z0-9` and single dashes), an optional excerpt (≤500), a body (≤100,000) and a status of `draft` or `published`.
- **PAGE-2** Guests and regular users get `404` for a draft, the same as a page that doesn't exist.
- **PAGE-3** Editors and admins can preview drafts at the public URL.
- **PAGE-4** `published_at` is set the first time a page is published and kept on later edits. Moving back to draft clears it.
- **PAGE-5** The home page lists only published pages, newest first.
- **PAGE-6** Page bodies are Markdown, rendered to HTML on the server and passed through an allowlist sanitizer: scripts, event handlers, iframes, inline styles and `javascript:` URLs are removed, and links get `rel="noopener noreferrer nofollow"`.
- **PAGE-7** Deleting a user keeps their pages and sets the author to none.

## Services

The same image runs as separate containers, chosen by `APP_ROLE`: `site` (public site and customer accounts) and `admin` (admin panel and staff sign-in). Tests use `all`.

- **SVC-1** The site service registers no `/admin` routes, and the admin service registers no public pages or sign-up. A route that isn't registered returns `404`, whatever the user's role.
- **SVC-2** Each service renders its own frontend bundle: shadcn-vue + Tailwind for the site, Nuxt UI for the admin. They share no JavaScript or CSS.
- **SVC-3** Outside debug mode, the site's content security policy allows no inline styles. Only the admin allows them, because Nuxt UI needs them.
- **SVC-4** *(design)* Site and admin use different hostnames and session cookie names, so signing in to one doesn't sign you in to the other.

## Admin safety

- **ADMIN-1** An admin can't remove their own admin role, suspend themselves, or delete themselves, so there's always at least one admin who can log in.
- **ADMIN-2** Setting a new password for another user signs that user out everywhere.
- **ADMIN-3** *(design)* The first admin is created from the command line (`user:create-admin`), never through a web form.

## Validation

- **VAL-1** *(design)* Each form's rules live in exactly one place: its Rust input struct.
- **VAL-2** Forms that opt in to live validation (Precognition) get errors only for the fields being validated, and nothing is saved during a live check.
- **VAL-3** Live validation also runs authorization, so a user who can't submit a form can't probe it either.
