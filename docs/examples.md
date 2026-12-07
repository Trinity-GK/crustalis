# Examples

With `EXAMPLES_ENABLED=true` each feature has a small working page that lists the files it's made of. Off unless set, so production has no such routes. Live examples need [Reverb running](realtime.md#setup).

## Admin (`/admin/examples`, staff only)

| Example | Shows | Files |
| --- | --- | --- |
| Live props | A counter every open copy reloads; no WebSocket code in Vue | `admin/examples/clicks.rs`, `LiveProps.vue` |
| Events and connection status | `useRealtime`, `to_others()`, a public broadcast, `useConnectionStatus` | `messages.rs`, `Events.vue` |
| Chat | History, live messages, who's online, typing via whispers | `chat.rs`, `Chat.vue` |
| Presence | `usePresence` member list | `channels.rs`, `Presence.vue` |
| Forms with live validation | Precognition against one set of Rust rules | `signups.rs`, `Forms.vue` |
| Typed requests | `useHttp` with a Rust-generated response type, typed routes | `clock.rs`, `Http.vue` |
| Interface building blocks | `PageMeta`, `PageActions`, `ClientOnly`, `LocalTime`, `t()`, `route()` | `Interface.vue` |

Handlers are in `src/http/handlers/admin/examples/`, pages in `resources/js/admin/pages/admin/examples/`.

## Site (`/examples`)

Server rendering and hydration, a server-set title and description (`head::merge`), prefetching links, Markdown with a responsive image, color mode, and live announcements from the admin's Events example on a public channel. Files: [src/http/handlers/examples.rs](../src/http/handlers/examples.rs), [Examples.vue](../resources/js/site/pages/Examples.vue).

## Removing them

Delete the handlers, pages, routes (`admin_examples` and `/examples` in `web.rs`), the `Example*` events, the example channels, `tests/examples.rs` and the `EXAMPLES_ENABLED` setting. They store nothing outside the cache.
