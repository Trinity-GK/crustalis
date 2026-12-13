# Co-editing: two people in one page

**Status:** agreed on 14 December 2026, with the answers under [Settled](#settled), and built as the `co_editing` module ([guide](../features/co-editing.md)). This is item 16 of [Popular modules](popular-modules.md#16-co_editing-two-people-in-one-page), which asked for a design first.

**Like:** Liveblocks, Google Docs, and Tiptap with Yjs.

## Today

- **One editor at a time.** Opening a page's editor claims a soft lock. Anyone else sees a read-only form and can press *Take over* (LOCK-1 to LOCK-5 in [Business rules](../business-rules.md#editing-locks)).
- **Presence.** The editor joins the presence channel `pages.{id}`. It shows who else has the page open, warns when one of them saves (`PageSaved`) and when the lock is taken (`PageLockTaken`).
- **Saving.** A save carries the `updated_at` it was loaded with and is refused if the page changed since (LOCK-4). Every save keeps the previous version as a [revision](../features/revisions.md).
- **Approvals.** A role with `pages.edit` but not `pages.publish` can't change a live page directly. Its save becomes the page's *pending change* for that language, which a publisher approves or rejects ([Approvals](../features/approvals.md)).
- **The body.** It's stored as Markdown. The **Visual** editor is Nuxt UI's Tiptap editor, with blocks as cards (`BlockNode`) whose fences are edited in forms. It opens a body only if writing it back gives the same HTML; otherwise the body opens in **Markdown**, a plain text area ([Markdown and blocks](../features/markdown-and-blocks.md)).

## What co-editing changes

People who may edit a page open it together and see each other's typing within a second. Each person sees the others' cursors and which block form they have open. There's no *Take over*. A save is still a normal save: one revision, or one pending change, through the same rules as today.

It's a module, `co_editing`, needing `pages`. When it's off, when realtime is off (`BROADCAST_CONNECTION=log`), or for anything it doesn't cover, today's lock works unchanged. Turning the module off must never lose a saved word.

## The decisions

### 1. The shared document

One [Yjs](https://yjs.dev) document per page and language, called a **session**. The first version shares the page's original language. Translations keep their own form as today, with its version check: sharing them can follow, one session per language.

| Part of the form | In the document | When two people change it at once |
| --- | --- | --- |
| Body, in the visual editor | `Y.XmlFragment "body"`, bound to Tiptap by its Collaboration extension (y-prosemirror) | Merged character by character, like a shared document |
| A block (hero, form, poll…) | One node in the body whose attributes are `kind` and `source` (the fence's text) | The whole block is one value: the last form saved wins. While someone has a block's form open, others see "Ada is editing this block" and its *Edit* is disabled |
| Title, excerpt | `Y.Text` each | Merged character by character |
| Slug, parent, publish time, tags, SEO fields, modules' page fields | `Y.Map "fields"`, one key each | The last change wins, per field |

**The saved page stays Markdown.** The document is a working copy, not a new storage format. Markdown is made from the document only when someone saves, by the saver's browser, with the same serializer the visual editor uses today. The server never turns the document back into Markdown, so there's one serializer, not a second copy of it in Rust.

**Which bodies are shared.** A session starts from the saved page, in the browser of the first person to open it. A body opens in a session only if it passes today's check, so that the visual editor would keep it as it is. A body that only opens in Markdown (a table, raw HTML) keeps today's lock in the first version. A later version can share it as `Y.Text` with a text-area binding, but mixing the two in one session isn't worth the trouble: a session is one or the other for its whole life.

**The Markdown tab** shows the document's Markdown, read-only, while the page is shared.

### 2. What happens to the page lock

With the module on, a page whose body can be shared has **no exclusive lock**. The lock is replaced by the session:

- Opening the editor joins the session. Only people who may edit the page can join, fetch it or send to it, as LOCK-5 says today.
- There's no *Take over* and no read-only form, since nobody is locked out.
- The 30-second heartbeat isn't needed: presence says who's in.
- **LOCK-4 stays.** A session remembers the `updated_at` it started from (its *base*). A save from the session is refused if the page was saved some other way since: through the API, an approval, a restored revision, the AI assistant or an import. A save from the session itself moves the base on for everyone in it.

Where there's no session (the module or realtime is off, or the body only opens in Markdown), the lock works exactly as today.

### 3. Saving and proposed changes while two people type

**Anyone in the session presses Save** for everyone. Their browser writes the document's current state as the normal form, and the save goes through the same handler, checks and rules as today. Everyone sees "Saved by Ada" and keeps typing; nothing is reloaded. Two saves close together are both fine. Each is a snapshot of the same document, and the later one wins, as a second save does today.

What a save does depends on the person pressing it, as today, and on whether a writer is working in the page:

| Page | Who presses Save | What happens |
| --- | --- | --- |
| Draft | Anyone who may edit | Saved directly: a revision |
| Live | A writer (edits need approval) | Becomes the page's pending change, replacing any earlier one, as a second save does today |
| Live | A publisher, with no writer working in the page | Saved directly: a revision |
| Live | A publisher, while a writer is working in the page | A warning first. **Publish anyway** saves directly, and the audit log records it as an approval of the writer's changes. **Cancel** saves nothing |

**A writer working in the page locks it against publishing.** A *writer* here is someone whose role can't publish pages, so their edits to a live page need approval. They are *working in the page* while the session holds changes of theirs that aren't live: anything they typed since the last save that went live. Sending their changes for approval doesn't end that, since the changes still aren't live. While it lasts, a save that would make the page live (Save on a live page, or publishing a draft) by a publisher, whose save would include the writer's typing, warns first: "Wren is working in this page. Their changes need approval." The publisher can then **Publish anyway**. The server enforces this too: a save from the session that would publish a writer's changes is refused unless it says it's publishing anyway. A save that goes live ends the lock, since the writer's changes are then live.

**Who wrote what.** The server knows who sent each change to the session. A save from the session is recorded as today (a revision, or a pending change, by the person who saved), and its entry in the audit log names everyone who changed the document since the last save ("with Wren").

**A pending change that already waits** is shown beside the form as today (*Live* and *Proposed*). A session starts from the live page, not from the proposal, as the form does today. Approving or rejecting while a session is open counts as a change made some other way, below.

**When the page changes some other way** while a session is open:

- If the session has no changes since its last save, it starts again from the new version, with a note.
- If it has, it says "This page was changed by Ed since you started", with **Keep editing** (saving will be refused until someone copies the work over or discards it) or **Start again from the new version**. It's the same choice LOCK-4 gives one person today.

### 4. Getting changes from one browser to another

Reverb is a relay with a 10 KB limit per message (`REVERB_APP_MAX_MESSAGE_SIZE`), and it keeps nothing. So the app server is where a session lives, with the [`yrs`](https://crates.io/crates/yrs) crate, Yjs in Rust:

- **Joining:** `GET /admin/pages/{page}/session` returns the session's state. A new session is empty until the first browser in starts it: it claims the start (`POST`), makes the document from the saved page in its editor, checks the body comes through the editor unchanged, and sends it (`PUT`, refused if the page was saved meanwhile). Others wait a moment and ask again. `DELETE` discards it.
- **Sending a change:** the browser sends its Yjs updates every 100 to 300 ms while typing: `POST …/session/updates`. The server checks permission, decodes the update with `yrs` (a broken update is refused), stores it, and broadcasts it as `SessionUpdated` on `pages.{id}`.
  - An update over 6 KB isn't put in the broadcast. The broadcast says only that there's news, and each browser fetches what it's missing by its *state vector*.
- **Cursors and open block forms** are short-lived, so they go browser to browser as whispers on the presence channel and are never stored. Reverb adds the sender's user id to every whisper on a presence channel, so the name next to a cursor comes from that, never from what the whisper says. Nobody can put someone else's name on a cursor.
- **After a dropped connection** the browser fetches what it's missing by its state vector and sends what it typed meanwhile. Yjs merges both, in any order and any number of times.

**Storage:** three tables, all deleted with the page:

- `co_editing_sessions`: page, language, base `updated_at`, the merged state, and when it was last changed.
- `co_editing_updates`: each update as it came, with who sent it. Every 50 updates they're merged into the session's state and deleted.
- `co_editing_authors`: who changed the document since the last save, and whether their edits need approval. A save clears those whose changes it saved; a writer's row stays until a save goes live.

Updates commute, so storing one is an insert, with no locking and no order to keep, which works with several app servers behind one database. A request for a session merges its waiting updates first.

**Limits:**

- 256 KB per update, and 2 MB per session. A change past that is refused with a note to save; a save then starts the session again from the saved page, which is what it holds.
- Sending is throttled per person like other admin writes.

### 5. Unsaved work

Today, closing the tab loses what wasn't saved. A session keeps it. When the last person leaves, the session stays, and the next one to open the page sees "Unsaved changes by Ada and Wren from Tuesday", with **Continue** or **Discard**. Discard deletes the session; the next one starts from the saved page. `co_editing:prune` deletes sessions nobody has changed for 14 days.

The saved page, the site, the API and search only ever see saved versions. Unsaved shared edits are never published, previewed for visitors, or included in exports.

### 6. Where the pages module needs a seam

The editor is the pages module's. It needs small hooks, so that the co-editing module can take over without the pages module knowing about Yjs:

- `PageHooks::editing_session(page, user)` returns how to join the page's session. When no module answers, the editor claims the lock as today.
- `PageHooks::session_saving` is asked before a save that names a session. It may refuse the save (a writer working in the page), and gives the version the save is checked against: the session's base.
- `PageHooks::session_saved` is told after such a save, to move the base on and clear the authors.
- The editor shows the module's `resources/js/admin/EditingSession.vue`, which binds the form to the document. The body editor accepts extra Tiptap extensions for it.

Content model entries keep the lock. Their fields are of many types, and sharing them can follow once pages work.

## The module's own "done when"

1. Two people in two browsers type in the same paragraph of a page's body and each sees the other's text within a second. Neither loses a character.
2. One edits a block in its form; the other sees "editing this block", then the new block when the form is saved.
3. Either presses Save. There's one revision, the save's audit entry names both, and the other person keeps typing without a reload.
4. A writer's save in a shared live page becomes its pending change. While a writer is working in the page, a publisher's save that would publish it warns first, naming the writer. **Publish anyway** saves it and is logged as an approval of the writer's changes.
5. Both close their tabs, then one reopens the page: the unsaved work is there, with *Continue* and *Discard*.
6. The page is changed through the API during a session. The session says so, and a save from it is refused until someone chooses.
7. With the module off, with realtime off, or for a body that only opens in Markdown, the lock works exactly as LOCK-1 to LOCK-5 say.
8. Tests cover the server's part with `yrs` alone, without a browser: merging, state-vector catch-up, refused broken updates, permissions, the base check and the prune. A browser check covers two windows typing at once.

## Costs and risks

- **Size.** On the server, `yrs` and its dependencies add build time. In the admin bundle, `yjs`, `y-prosemirror` and Tiptap's Collaboration and caret extensions add some tens of kilobytes (gzipped) to the editor. They're loaded only when a session starts, so a site without the module pays nothing.
- **Undo.** Under collaboration, Tiptap's undo becomes Yjs's, which undoes only your own changes. That's what people expect, but it's a change worth a line in the guide.
- **The serializer is the contract.** Saving trusts the browser's Markdown, as today, and the server still renders and sanitizes it on every view. A broken browser can only save what it could save alone today.
- **Two-browser checks need Reverb on a spare port.** The local `.env` points Reverb at 8080, so local checks start it with `REVERB_SERVER_PORT` and `REVERB_PORT` set to another port. Browsers learn the address at runtime, so no rebuild is needed.

## Settled

The three questions this note asked, as answered on 14 December 2026:

1. **A writer's typing reaching a live page through a publisher's save.** While a writer is working in a shared live page, the page is locked against publishing. A publisher who saves gets a warning naming the writer, and can publish anyway, which the audit log records as an approval (section 3).
2. **How long unsaved sessions last.** 14 days.
3. **Markdown-only bodies and content entries.** They keep the lock in the first version.
