---
name: cms-realtime
description: Adds live updates to this CMS with Reverb WebSockets, Laravel Echo and Inertia live props (broadcast events, channel authorization, live props, useRealtime, usePresence, whispers, connection status) and tests them. Use when a screen should update without reloading, for presence/"who's here", chat, typing indicators or notifications.
---

# Live updates

Full guide: `docs/realtime.md`. Working references: the examples module, `modules/examples/src/admin/` (clicks, messages, chat) and `modules/examples/resources/js/admin/pages/admin/examples/`.

## 1. Event (`src/events/mod.rs`)

```rust
#[derive(Event)]
#[event(broadcast(private = "reports.{report_id}", immediately))]
pub struct ReportUpdated {
    pub report_id: u64,
}
```

- `immediately` for anything updating an open screen. Without it the broadcast is queued and waits for the worker's poll (measured ~2.3 s vs ~11 ms).
- Only `pub` fields are sent, and every subscriber gets the same payload: never include data some subscribers may not see. Prefer sending nothing and letting a live prop reload per user.
- Visibility: `private`, `presence`, or `public` (anyone can listen: public data only).

## 2. Channel rule (`src/routes/channels.rs`)

```rust
channel.private("reports.{report}", async |report: Report, user: Authenticated<User>| -> laravel::Result<bool> {
    user.can(ReportPolicy::view, &report).await
});
channel.presence("reports.{report}.viewers", viewers); // returns Option<Member> with only what others may see
```

Unregistered private/presence channels are refused. Public channels need no rule.

## 3. Dispatch

- From a handler: `ReportUpdated { report_id }.dispatch().await?`, or `crate::emit!(ReportUpdated { .. })` to report instead of fail.
- Skip the tab that made the change: `laravel::broadcast::event(e).to_others().await` (Inertia sends `X-Socket-ID`).
- If the request already saved data, report a broadcast error instead of returning it (`if let Err(e) = .. { laravel::report(e) }`).

## 4. UI (pick the least code)

- **Live prop, no Vue code:**
  `report => inertia::lazy(load).live(inertia::on(&ReportUpdated { report_id })?)`. The prop reloads (throttled to 1/s) when the event fires.
- **Callback:** `useRealtime<T>('reports.5', 'ReportUpdated', (e) => ...)` or `usePublicRealtime` from `@/shared/realtime`.
- **Presence and whispers:**
  ```ts
  const { members, others, whisper } = usePresence<EventPayload, Whisper>(
      `reports.${id}.viewers`, page.props.auth.user?.id,
      { ReportUpdated: (e) => ... },          // server events
      { typing: (w) => ... },                 // whispers from other browsers
  );
  whisper('typing', { id, name });             // never stored, never hits the app
  ```
- **Status badge:** `useConnectionStatus()` (only call when `realtimeEnabled()`).

All helpers no-op when `BROADCAST_CONNECTION` isn't `reverb`, so pages must still work without live updates.

## 5. Tests

```rust
let broadcasts = broadcast::fake();
// ...act...
broadcasts.assert_broadcasted_where::<ReportUpdated>(|e| {
    e.channels == ["private-reports.5"] && e.payload["report_id"] == 5 && !e.queued
});
```

Channel rules: post `socket_id` and `channel_name` to `/broadcasting/auth` (app configured with `BROADCAST_CONNECTION=reverb` and `REVERB_APP_*`), asserting 200 for allowed and 403 for others. See `tests/kernel/realtime.rs`.

## Run it locally

`.env`: `BROADCAST_CONNECTION=reverb` plus `REVERB_APP_ID/KEY/SECRET`; run `npm run dev:reverb` next to `npm run dev`. To check end to end, open the page in two browsers signed in as different users.
