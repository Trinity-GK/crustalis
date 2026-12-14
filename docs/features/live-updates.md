# Live updates

Live updates refresh open screens without a reload: the admin overview and pages list when content changes, the page editor when someone else saves or takes over, and approved comments for everyone reading a post. The app publishes broadcasts to a Pusher-protocol WebSocket server (the bundled Reverb, managed Reverb, Pusher or a compatible one), and browsers listen with Laravel Echo. Without a WebSocket server everything still works; pages just don't update by themselves.

## In the admin

Nothing to set up per screen. With a WebSocket server running:

- **Overview**: counts and **Waiting for your approval** update while it's open.
- **Pages** and **Posts** lists: new pages, the trash count and **Awaiting approval** marks update.
- **Page editor**: "Also editing: :names" shows who else has the page open; ":name saved this page." offers **Load latest version**; and the editing lock can be taken over ([Page locks](page-locks.md)).
- **Comments** (module): an approved comment appears at once under the post for its readers.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `BROADCAST_CONNECTION` | `log` | `reverb` turns live updates on; `log` leaves them off |
| `REVERB_APP_ID`, `REVERB_APP_KEY`, `REVERB_APP_SECRET` | | Any strings. The secret never leaves the server |
| `REVERB_HOST`, `REVERB_PORT`, `REVERB_SCHEME` | | Where the app publishes |
| `REVERB_PUBLIC_URL` | | Where browsers connect, if different (`wss://ws.example.com`) |

Locally, set these in `.env` and run the server next to `npm run dev`:

```ini
BROADCAST_CONNECTION=reverb
REVERB_APP_ID=local
REVERB_APP_KEY=local-key
REVERB_APP_SECRET=local-secret
```

```sh
npm run dev:reverb        # cargo run -- reverb:start, on port 8080
```

In production, run `app reverb:start` as its own service, or use a managed Pusher-protocol server. `reverb:start` keeps connections in memory, so it suits one server. Browsers get the address and public key from the shared `realtime` prop at runtime, and the content security policy allows that WebSocket origin.

## For developers

**1. An event.** Only `pub` fields are sent, and every subscriber gets the same payload. Use `immediately` for anything that updates an open screen; without it the broadcast waits for the queue worker. From the comments module:

```rust
#[derive(Event)]
#[event(broadcast(public = "comments.{page_id}", immediately))]
pub struct CommentPublished {
    pub page_id: u64,
    pub comment: CommentView,
}

// When a comment is approved:
cms_kernel::emit!(CommentPublished {
    page_id: comment.page_id,
    comment: comment.view(),
});
```

Channels are `public = …`, `private = …` or `presence = …`. To leave out the tab that made the change, dispatch with `to_others()`, as the editor's save does:

```rust
if let Err(error) = laravel::broadcast::event(saved).to_others().await {
    laravel::report(error);
}
```

**2. A channel rule** for private and presence channels, in [src/routes/channels.rs](../../src/routes/channels.rs), or a module's `channels()` hook. Unregistered channels are refused. Public channels need no entry; never put private data on one.

```rust
channel.private("staff", staff);
channel.presence("pages.{page}", page_editors); // the pages module's `channels` hook
```

A private rule returns `bool`; a presence rule returns `Option<Member>` with what others may see.

**3. The screen**, from least to most code:

- **A live prop** needs no frontend code. Inertia reloads just that prop when the event fires (at most once a second). From the overview ([dashboard.rs](../../modules/admin/src/dashboard.rs)):

  ```rust
  props! {
      tiles => inertia::lazy(async move || tiles(&viewer).await).live(inertia::on(&ContentChanged {})?),
  }
  ```

- **`useRealtime` / `usePublicRealtime`** call back with the payload. From the comments' [PageSection.vue](../../modules/comments/resources/js/site/PageSection.vue):

  ```ts
  import { usePublicRealtime } from '@/shared/realtime';

  usePublicRealtime<{ comment: CommentView }>(`comments.${props.data.pageId}`, 'CommentPublished', ({ comment }) => {
      if (!comments.value.some((known) => known.id === comment.id)) {
          comments.value = [...comments.value, comment];
      }
  });
  ```

- **`usePresence(channel, userId, events, whispers)`** returns reactive `members` and `others`, and `whisper(name, payload)` for browser-to-browser messages such as "is typing…".
- **`useConnectionStatus()`** gives the connection's state, for a badge.

All four come from [resources/js/shared/realtime.ts](../../resources/js/shared/realtime.ts). The examples module has working demos of each ([Examples](examples.md)).

**Test** with `broadcast::fake()` (from the comments module's tests):

```rust
let broadcasts = laravel::broadcast::fake();
// … approve the comment …
broadcasts.assert_broadcasted_where::<CommentPublished>(|event| {
    event.channels == [format!("comments.{}", post.id)] && event.payload["comment"]["id"] == comment.id
});
```

Test channel rules by posting to `/broadcasting/auth` ([tests/kernel/realtime.rs](../../tests/kernel/realtime.rs)).

## Limits and gotchas

- Only staff (with 2FA set up, when it's required) may listen on `staff`, and only people who may edit a page may join its `pages.{id}` presence channel.
- Queued broadcasts (without `immediately`) took over 2 seconds in measurements, against about 11 ms.
- A broadcast that fails is reported and dropped; the next page load shows the same data anyway.
- `ContentChanged` carries no data, so nothing reaches a subscriber that their next page load wouldn't show.
- Several app servers need a managed or clustered WebSocket server, not one `reverb:start`.

## See also

- [Realtime](../realtime.md), [Getting started → Live updates locally](../getting-started.md#live-updates-locally), the LIVE rules in [Business rules](../business-rules.md#live-updates)
- [src/events/mod.rs](../../src/events/mod.rs), [src/routes/channels.rs](../../src/routes/channels.rs), [src/support/realtime.rs](../../src/support/realtime.rs)
