# Co-editing: two people in one page

**Status:** proposed, waiting for agreement. Nothing is built yet. This is item 16 of [Popular modules](popular-modules.md#16-co_editing-two-people-in-one-page), which asks for a design first.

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

One [Yjs](https://yjs.dev) document per page and language, called a **session**. Translations are separate sessions, as they are separate forms today.

| Part of the form | In the document | When two people change it at once |
| --- | --- | --- |
| Body, in the visual editor | `Y.XmlFragment "body"`, bound to Tiptap by its Collaboration extension (y-prosemirror) | Merged character by character, like a shared document |
| A block (hero, form, poll…) | One node in the body whose attributes are `kind` and `source` (the fence's text) | The whole block is one value: the last form saved wins. While someone has a block's form open, others see "Ada is editing this block" and its *Edit* is disabled |
| Title, excerpt | `Y.Text` each | Merged character by character |
| Slug, parent, publish time, tags, SEO fields, modules' page fields | `Y.Map "fields"`, one key each | The last change wins, per field |

**The saved page stays Markdown.** The document is a working copy, not a new storage format. Markdown is made from the document only when someone saves, by the saver's browser, with the same serializer the visual editor uses today. The server never turns the document back into Markdown, so there's one serializer, not a second copy of it in Rust.

**Which bodies are shared.** A session starts from the saved page. A body opens in a session only if it passes today's check, so that the visual editor would keep it as it is. A body that only opens in Markdown (a table, raw HTML) keeps today's lock in the first version. A later version can share it as `Y.Text` with a text-area binding, but mixing the two in one session isn't worth the trouble: a session is one or the other for its whole life.

**The Markdown tab** shows the document's Markdown and can't be edited while someone else is in the session. Alone in a session, switching to Markdown works as today: the document is dropped and starts again from the text when switching back.

### 2. What happens to the page lock

With the module on, a page whose body can be shared has **no exclusive lock**. The lock is replaced by the session:

- Opening the editor joins the session. Only people who may edit the page can join, fetch it or send to it, as LOCK-5 says today.
- There's no *Take over* and no read-only form, since nobody is locked out.
- The 30-second heartbeat isn't needed: presence says who's in.
- **LOCK-4 stays.** A session remembers the `updated_at` it started from (its *base*). A save from the session is refused if the page was saved some other way since: through the API, an approval, a restored revision, the AI assistant or an import. A save from the session itself moves the base on for everyone in it.

Where there's no session (the module or realtime is off, or the body only opens in Markdown), the lock works exactly as today.

### 3. Saving and proposed changes while two people type

**Anyone in the session presses Save** for everyone. Their browser writes the document's current state as the normal form, and the save goes through the same handler, checks and rules as today. Everyone sees "Saved by Ada" and keeps typing; nothing is reloaded. Two saves close together are both fine. Each is a snapshot of the same document, and the later one wins, as a second save does today.

What a save does depends on the person pressing it, as today:

| Page | Who presses Save | What happens |
| --- | --- | --- |
| Draft | Anyone who may edit | Saved directly: a revision |
| Live | A publisher | Saved directly: a revision |
| Live | A writer (edits need approval) | Becomes the page's pending change for that language, replacing any earlier one, as a second save does today |

**A writer's words reaching the live page through a publisher's save.** If a writer and a publisher share a live page, the publisher's save includes the writer's typing. That's the publisher approving it, so it's allowed, but never silently. When the session has edits since the last save from someone whose edits need approval, the publisher's Save asks: "This includes changes by Wren, which need approval. Publish them?" Yes saves, and the audit log records it as an approval of those changes.

**Who wrote what.** The server knows who sent each change to the session. A revision, or a pending change, records the person who saved it, as today, plus everyone who changed the document since the last save. The revisions list shows them ("Ada, with Wren").

**A pending change that already waits** is shown beside the form as today (*Live* and *Proposed*). A session starts from the live page, not from the proposal, as the form does today. Approving or rejecting while a session is open counts as a change made some other way, below.

**When the page changes some other way** while a session is open:

- If the session has no changes since its last save, it starts again from the new version, with a note.
- If it has, it says "This page was changed by Ed since you started", with **Keep editing** (saving will be refused until someone copies the work over or discards it) or **Start again from the new version**. It's the same choice LOCK-4 gives one person today.

### 4. Getting changes from one browser to another

Reverb is a relay with a 10 KB limit per message (`REVERB_APP_MAX_MESSAGE_SIZE`), and it keeps nothing. So the app server is where a session lives, with the [`yrs`](https://crates.io/crates/yrs) crate, Yjs in Rust:

- **Joining:** `GET /admin/pages/{page}/sessions/{locale}` returns the session's state, starting it from the saved page if there's none.
- **Sending a change:** the browser sends its Yjs updates every 100 to 300 ms while typing: `POST …/sessions/{locale}/updates`. The server checks permission, decodes the update with `yrs` (a broken update is refused), stores it, and broadcasts it as `SessionUpdated` on `pages.{id}`.
  - An update over 8 KB isn't put in the broadcast. The broadcast says only that there's news, and each browser fetches what it's missing by its *state vector*.
- **Cursors and open block forms** are short-lived, so they go browser to browser as whispers on the presence channel and are never stored. Reverb adds the sender's user id to every whisper on a presence channel, so the name next to a cursor comes from that, never from what the whisper says. Nobody can put someone else's name on a cursor.
- **After a dropped connection** the browser fetches what it's missing by its state vector and sends what it typed meanwhile. Yjs merges both, in any order and any number of times.

**Storage:** two tables, both deleted with the page:

- `co_editing_sessions`: page, language, base `updated_at`, the merged state, and when it was last changed.
- `co_editing_updates`: each update as it came, with who sent it. Every 50 updates, and at each save, they're merged into the session's state and deleted.

Updates commute, so storing one is an insert, with no locking and no order to keep, which works with several app servers behind one database. A request for a session merges its waiting updates first.

**Limits:**

- 256 KB per update, and 2 MB per session.
- Past that, the session closes and the page falls back to the lock with a note.
- Sending is throttled per person like other admin writes.

### 5. Unsaved work

Today, closing the tab loses what wasn't saved. A session keeps it. When the last person leaves, the session stays, and the next one to open the page sees "Unsaved changes by Ada and Wren from Tuesday", with **Continue** or **Discard**. Discard deletes the session; the next one starts from the saved page. `co_editing:prune` deletes sessions nobody has changed for 14 days.

The saved page, the site, the API and search only ever see saved versions. Unsaved shared edits are never published, previewed for visitors, or included in exports.

### 6. Where the pages module needs a seam

The editor is the pages module's. It needs one small hook, so that the co-editing module can take over without the pages module knowing about Yjs:

- `PageHooks::editing_session(page, locale, user)` returns whether the page is shared, and how to join. When it returns nothing, the editor claims the lock as today.
- The body editor accepts extra Tiptap extensions and a source for the other fields, so the co-editing module's admin code can bind them to the document.

Content model entries keep the lock. Their fields are of many types, and sharing them can follow once pages work.

## The module's own "done when"

1. Two people in two browsers type in the same paragraph of a page's body and each sees the other's text within a second. Neither loses a character.
2. One edits a block in its form; the other sees "editing this block", then the new block when the form is saved.
3. Either presses Save. There's one revision, naming both, and the other person keeps typing without a reload.
4. A writer's save in a shared live page becomes its pending change. A publisher's save that includes a writer's typing asks first and is logged as an approval.
5. Both close their tabs, then one reopens the page: the unsaved work is there, with *Continue* and *Discard*.
6. The page is changed through the API during a session. The session says so, and a save from it is refused until someone chooses.
7. With the module off, with realtime off, or for a body that only opens in Markdown, the lock works exactly as LOCK-1 to LOCK-5 say.
8. Tests cover the server's part with `yrs` alone, without a browser: merging, state-vector catch-up, refused broken updates, permissions, the base check and the prune. A browser check covers two windows typing at once.

## Costs and risks

- **Size.** On the server, `yrs` and its dependencies add build time. In the admin bundle, `yjs`, `y-prosemirror` and Tiptap's Collaboration and caret extensions add some tens of kilobytes (gzipped) to the editor. They're loaded only when a session starts, so a site without the module pays nothing.
- **Undo.** Under collaboration, Tiptap's undo becomes Yjs's, which undoes only your own changes. That's what people expect, but it's a change worth a line in the guide.
- **The serializer is the contract.** Saving trusts the browser's Markdown, as today, and the server still renders and sanitizes it on every view. A broken browser can only save what it could save alone today.
- **Two-browser checks need Reverb on a spare port.** The local `.env` points Reverb at 8080, so local checks start it with `REVERB_SERVER_PORT` and `REVERB_PORT` set to another port. Browsers learn the address at runtime, so no rebuild is needed.

## Questions to agree

1. Is a publisher's save that includes a writer's typing acceptable with the question and the audit record (section 3), or should a shared live page take only the writer's pending change path for everyone while a writer is in it?
2. Should unsaved sessions last 14 days, or be shorter?
3. Is leaving Markdown-only bodies and content entries on the lock fine for the first version?
