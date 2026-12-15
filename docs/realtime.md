# Realtime (WebSockets)

The app publishes broadcasts to a Pusher-protocol server: the bundled `reverb:start`, Laravel Cloud's managed Reverb, Pusher, or any compatible server. Browsers connect with Laravel Echo.

## Setup

```ini
BROADCAST_CONNECTION=reverb        # `log` (local default) turns live updates off
REVERB_APP_ID=...                  # any strings; the secret never leaves the server
REVERB_APP_KEY=...
REVERB_APP_SECRET=...
REVERB_HOST=localhost              # where the app publishes
REVERB_PORT=8080
REVERB_SCHEME=http
REVERB_PUBLIC_URL=                 # where browsers connect, if different (e.g. wss://ws.example.com)
```

Run `npm run dev:reverb` locally; Docker Compose has a `reverb` service. Browsers get the address and public key from the shared `realtime` prop at runtime, so one build works anywhere. When it's `null`, pages work but don't update by themselves, and browsers never download Echo or its WebSocket client: [realtime.ts](../resources/js/shared/realtime.ts) loads them before the app starts, only when the prop is set. The CSP allows that WebSocket origin.

`reverb:start` is one process with connections in memory: fine for one server. For several, use managed Reverb, Pusher or another compatible server.

## Adding a live feature

**1. Event** in [src/events/mod.rs](../src/events/mod.rs):

```rust
#[derive(Event)]
#[event(broadcast(private = "orders.{order_id}", immediately))]
pub struct OrderUpdated {
    pub order_id: u64,   // only `pub` fields are sent; every subscriber gets the same payload
}
```

Use `immediately` for anything that updates an open screen. Without it the broadcast goes through the queue and waits for the worker's next poll (over 2 seconds measured, versus about 11 ms).

**2. Channel** in [src/routes/channels.rs](../src/routes/channels.rs): who may listen.

```rust
channel.private("orders.{order}", async |order: Order, user: Authenticated<User>| order.user_id == user.id);
channel.presence("rooms.{room}", ...); // returns Some(Member) with what others may see
```

Unregistered channels are refused. Public channels need no entry; never put private data on one.

**3. UI**, from least to most code:

- **Live prop** (no frontend code): `orders => inertia::lazy(load).live(inertia::on(&OrderUpdated { order_id })?)`. Inertia reloads just that prop when the event fires (at most once a second).
- `useRealtime(channel, event, callback)` / `usePublicRealtime(...)` from [realtime.ts](../resources/js/shared/realtime.ts).
- `usePresence(channel, userId, events, whispers)` returns reactive `members` and `others`, and `whisper(name, payload)` for browser-to-browser messages such as "is typing…".
- `useConnectionStatus()` for a connection badge, and `currentSocketId()` for a request made with `fetch` that broadcasts should skip.

Import these from `@/shared/realtime`, never from `@laravel/echo-vue` or `laravel-echo` directly: a static import would put Echo back on every page.

Dispatch with `laravel::broadcast::event(e).to_others()` to skip the tab that made the change; Inertia sends the tab's socket ID with each request.

## What's live today

| Where | How |
| --- | --- |
| Admin overview (counts, approvals), pages list | Live props on `ContentChanged` (private `staff`) |
| Page editor | Presence on `pages.{id}`: who else is editing, warning when someone saves (`PageSaved`), and the soft editing lock being taken over (`PageLockTaken`, see LOCK-1 to LOCK-5) |
| Comments | New comments appear on the page as they're approved: public `comments.{page_id}`, `CommentPublished` (the `comments` module) |
| Examples | Live props, events, presence, chat with typing indicators, public announcements |

## Testing

`broadcast::fake()` records broadcasts: assert channels, payload, the excluded socket and `queued`. Test channel rules by posting to `/broadcasting/auth`. See [tests/kernel/realtime.rs](../tests/kernel/realtime.rs).
