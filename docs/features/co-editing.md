# Co-editing

The `co_editing` module lets several people edit a page at once. What each one types shows up in the others' editors within a moment, with their cursors and names, and nobody's text is lost. Without it, a page has one editor at a time, and everyone else waits behind its [lock](../business-rules.md#editing-locks). It needs the `pages` module and live updates (Reverb, `BROADCAST_CONNECTION=reverb`). Without live updates, pages keep their lock, and `laravel doctor` says why.

The design, and the questions settled before it was built, are in [the design note](../plans/co-editing.md).

## Editing together

Open a page's editor while someone else has it open, and you're both in the same shared document:

- **Title and excerpt** merge as text, like the body: two people can type in the same line.
- **The body** merges in the visual editor. Each person's cursor and selection show in the others' editors, in their own colour, with their name.
- **A block's form** (a hero, a gallery, a poll…) is edited by one person at a time. While someone has it open, the others see "Ada is editing this block", and its **Edit** button waits until they're done.
- **Other fields** (the address, status, tags, SEO, the page's own fields) are one value each: the last change wins, and everyone sees it.

The **Markdown** tab is read-only while a page is shared, since the shared document is the visual one. When a page's body doesn't come through the visual editor unchanged (some hand-written Markdown doesn't), it isn't shared and keeps its lock, as without the module.

Translations aren't shared yet. They keep their own form, and the lock, as before.

## Saving

**Anyone presses Save** for everyone. It saves the shared document as the page's normal save, with the same checks: one revision, by the person who saved, and the others see "Ada saved the page" and keep typing. The audit log names everyone who changed the document since the last save ("Saved “About” with Wren").

What a save does depends on who presses it:

| Page | Who presses Save | What happens |
| --- | --- | --- |
| Draft | Anyone who may edit it | Saved |
| Live | A writer (a role that can't publish pages) | Sent for approval, as a writer's save is without the module |
| Live, or a draft being published | A publisher, with no writer working in the page | Saved |
| Live, or a draft being published | A publisher, while a writer is working in the page | A warning naming the writer first. **Publish anyway** saves, and the audit log records it as approving the writer's changes. **Cancel** saves nothing |

A writer is *working in the page* from their first change until a save puts the page live. Sending their changes for approval doesn't end it, since they aren't live yet.

**When the page is saved some other way** (an import, the API, approving a change, a restore) while it's being edited together, the session notices. With no unsaved changes, it starts again from the new version. With some, it says so: **Keep editing** (saving from it is refused until it's sorted out, so copy what you need) or **Start again from the new version**.

## Unsaved work

Closing the tab doesn't lose anything: the shared document stays on the server. The next person to open the page sees "Unsaved changes by Ada and Wren" with when they were made, and chooses **Continue** or **Discard them**. Discarding starts everyone in the page again from the saved version, and is in the audit log.

The site, previews, the API, search and exports only ever see saved versions. `co_editing:prune` deletes shared documents nobody has changed for 14 days, daily at 04:10 UTC.

## How it works

Each page being edited has one [Yjs](https://yjs.dev) document. The browsers edit it with Tiptap's collaboration extension; the server keeps it with [`yrs`](https://crates.io/crates/yrs), Yjs in Rust, in three tables (`co_editing_sessions`, `co_editing_updates`, `co_editing_authors`), deleted with the page.

1. The first browser in claims the start, makes the document from the saved page, and sends it. Others wait a moment and join.
2. Each browser sends its changes every 150 ms. The server checks that the sender may edit the page and that the change is one, stores it and passes it on over the page's presence channel. A change too big for a broadcast is announced instead, and each browser fetches what it lacks.
3. After a dropped connection, a browser fetches what it missed and sends what it typed meanwhile. Changes merge in any order and any number of times.
4. Cursors and open block forms go browser to browser as whispers on the presence channel and are never stored. The name beside a cursor comes from the WebSocket server's record of who sent it, so nobody can put someone else's name on one.

A change is limited to 256 KB and a document to 2 MB. Past that, changes are refused with a note to save, and the save starts the document again from the saved page.

The pages module knows nothing of Yjs. It asks its `PageHooks` whether a page is shared (`editing_session`), before a save from a shared document (`session_saving`, which can refuse it and gives the version to check against), and after one (`session_saved`). The editor shows the module's `EditingSession.vue`, which binds the form to the document, and the body editor takes its extensions.

## Settings

| Setting | Default | What it does |
| --- | --- | --- |
| `CO_EDITING_ENABLED` | `true` | Share pages between the people editing them. When it's `false`, every page uses its lock. |
| `SCHEDULE_CO_EDITING_PRUNE` | `10 4 * * *` | When `co_editing:prune` runs (cron, UTC). `off` stops it. |

Changes are throttled to 900 a minute per person, and starting a document to 30.

Remove the module with `npm run module:remove co_editing`. Pages go back to their lock. Unsaved shared work stays in the module's tables, which `module:remove` lists, until you drop them.
