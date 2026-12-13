# Examples

The examples are a [module](modules.md) in [modules/examples](../modules/examples). With `EXAMPLES_ENABLED=true` each feature has a small working page that lists the files it's made of. Off unless set, so production has no such routes. Live examples need [Reverb running](realtime.md#setup).

## Admin (`/admin/examples`, staff only)

| Example | Shows | Files |
| --- | --- | --- |
| Live props | A counter every open copy reloads; no WebSocket code in Vue | `admin/examples/clicks.rs`, `LiveProps.vue` |
| Events and connection status | `useRealtime`, `to_others()`, a public broadcast, `useConnectionStatus` | `messages.rs`, `Events.vue` |
| Chat | History, live messages, who's online, typing via whispers | `chat.rs`, `Chat.vue` |
| Presence | `usePresence` member list | `channels.rs`, `Presence.vue` |
| Forms with live validation | Precognition against one set of Rust rules | `signups.rs`, `Forms.vue` |
| Typed requests | `useHttp` with a Rust-generated response type, typed routes | `clock.rs`, `Http.vue` |
| Content modelling | Recipes, a content type using every field kind (a repeatable ingredients group included), with translations and revisions; page fields, a content check, a block and an AI tool, where to define a type or a global without code (Admin → Content model) | `lib.rs`, `tools.rs`, `Content.vue` |
| Email templates | MJML templates with the site's email style, a live preview and versions, and how a module sends one | `Email.vue` |
| Notices | A kind of notice declared by the module (`Module::notices`) and sent to yourself with `notices::send`, arriving as your choices on Admin → Notifications say: the bell, email, chat or, with `web_push`, your browser | `notices.rs`, `Index.vue` |
| Interface building blocks | `PageMeta`, `PageActions`, `ClientOnly`, `LocalTime`, `Placeholders`, `t()`, `route()` | `Interface.vue` |

Handlers are in `modules/examples/src/admin/`, pages in `modules/examples/resources/js/admin/pages/admin/examples/`, and routes, channels and events in [modules/examples/src/lib.rs](../modules/examples/src/lib.rs).

## Site (`/examples`)

Server rendering and hydration, a server-set title and description (`head::merge`), prefetching links, Markdown with a responsive image, the `company` global (`page.props.modules.pages.globals`), [goals](features/analytics.md#in-the-admin) heard from a `data-goal` button and a `reach()` call, color mode, and live announcements from the admin's Events example on a public channel. Files: [site.rs](../modules/examples/src/site.rs), [Examples.vue](../modules/examples/resources/js/site/pages/Examples.vue).

## Plugins

[modules/plugins/examples/opening-notice](../modules/plugins/examples/opening-notice) is a complete [plugin](features/plugins.md): a block with a template, two settings, a permission, a sidebar link and Japanese labels. `cargo run -- plugins:pack modules/plugins/examples/opening-notice` packs it; the plugins module's tests pack, install and render it.

[modules/plugins/examples/countdown](../modules/plugins/examples/countdown) is a plugin with code, in Rust with the `cms-plugin` SDK: a block that counts the days to a date, a check for countdowns whose date has passed, `/plugins/countdown/days?date=…`, a `days_until` AI tool, a daily run that keeps a record, and an admin screen of dates (a table, a form and remove buttons) whose next date shows as a card on the overview, and it counts the pages that went live through the `page.went_live` event. The tests build it to WebAssembly, pack, install and run every part ([how to build it](features/plugins.md#plugins-with-code)).

[modules/plugins/examples/auto-email](../modules/plugins/examples/auto-email) is a plugin that sends one of the site's email templates when something happens, now or later: a thank-you to someone who wrote in, a note to staff an hour later, or a new post to the subscribers in its language. Its rules are kept in records and set up on its admin screen ([automated email](features/plugins.md#automated-email)).

## Removing them

`npm run module:remove examples`, then delete `modules/examples` if you won't want it back. They store nothing outside the cache.
