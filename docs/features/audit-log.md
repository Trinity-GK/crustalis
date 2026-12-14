# Audit log

The audit log records who did what, to what, and from where: sign-ins and failures, lockouts, 2FA changes, and every change staff make in the admin. Entries are kept for a year.

## In the admin

Open **Admin → Audit log** (permission `audit.view`). The newest entries come first, 50 to a page, with **When**, **Who**, **What** and **IP**.

**Filter by kind** with the menu at the top. It lists every kind of event in this site's log, modules' included: **Sign-ins and security** (`auth.`: sign-ins, failures, lockouts, 2FA, sessions), **Pages**, **Entries**, **Users**, **Roles**, **Media**, **Impersonation** (signing in as a customer, and stopping), **System** (backups, failed jobs), **Redirects**, **Webhooks** and so on. A kind the admin has no name for shows its prefix.

**Filter by person.** **Their activity** on a user's edit screen lists only what they did (`/admin/audit?actor=<user id>`); **By :name** at the top says so, and its cross shows everyone again. The two filters combine.

**Details.** An entry that recorded more (the old and new address of a redirect, what an AI assistant did) has a **Details** line that opens it.

**Recent activity** on **Admin → Overview** shows the latest entries too; each links to the page, entry, user or role it's about while that still exists and you may open it. The count tiles above it open their lists.

Entries are stored in English and shown in your language. An action an AI assistant took shows as its person's, with `"via": "AI assistant (<name>)"` in its details.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `SCHEDULE_PRUNE` | `0 3 * * *` | When `cms:prune` deletes entries older than a year; modules prune at the same time (the pages module's 30-day trash, `pages:prune`) |
| `TRUSTED_PROXIES` | | Whose `X-Forwarded-For` is believed; without it, behind a load balancer, every entry shows the balancer's IP |

## For developers

Record an entry with `support::audit::Entry` ([src/support/audit.rs](../../src/support/audit.rs)). The redirects module does it like this:

```rust
use cms_kernel::support::audit::Entry;

Entry::new("redirect.created", format!("Added a redirect from {from_path}"))
    .by(user.id)                 // who did it
    .on("redirect", redirect.id) // what it was done to
    .record()
    .await;
```

`.with(json!({ … }))` adds details. `record()` never fails the request: if the write fails, the error is reported instead. The client IP and browser are added for you.

Name events `<thing>.<what happened>`, so the prefix filter finds them. Write the description in English. **Every description needs a Japanese pattern**, with the variable parts as `:name` placeholders, in `resources/lang/ja/server.json` (`messages`), or in a module's own `lang/ja/server.json`:

```json
{
    "messages": {
        "Added a redirect from :path": ":path からのリダイレクトを追加しました"
    }
}
```

For the core's entries, also add one example to `DESCRIPTIONS` in [tests/kernel/audit_translations.rs](../../tests/kernel/audit_translations.rs), which fails when a description has no translation.

Prune by hand:

```sh
cargo run -- cms:prune
```

## Limits and gotchas

- On a [multi-site](multi-site.md) installation each entry belongs to the site it was made on (`audit_logs.site_id`). The admin shows the log of the site being worked on, so switch sites to see another's.
- Failed sign-ins record the email that was tried, even when no account has it.
- Entries name the actor by id. When a user is deleted, their entries stay without naming them.
- The page filters by kind and person only; there is no date range or free-text search.

## See also

- [Users and security](../users-and-security.md#audit-log), and the AUDIT and I18N-8 rules in [Business rules](../business-rules.md#audit-log)
- [modules/admin/src/audit_logs.rs](../../modules/admin/src/audit_logs.rs), [src/listeners/mod.rs](../../src/listeners/mod.rs), [src/models/audit_log.rs](../../src/models/audit_log.rs)
