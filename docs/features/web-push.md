# Browser notifications

The `web_push` module sends notifications to browsers, even with the site closed, like Laravel's web push channel or OneSignal. It adds two things:

- **For staff:** their notices in the browser, as a **Browser** column next to email and chat in their [notification choices](../notifications.md#browser).
- **For visitors:** a **New posts in your browser** button at the foot of the site. They choose every new post or only posts with some tags. Nothing is asked when a page loads.

Pushes are encrypted for each browser and signed with the site's key (Web Push with VAPID), then sent from the queue, a hundred browsers to a job. It needs the `pages` and `notifications` modules.

## Setting it up

Make a key pair and put it in `.env`:

```shell
laravel web-push:keys
```

```dotenv
WEB_PUSH_PUBLIC_KEY=BM…
WEB_PUSH_PRIVATE_KEY=x2…
# Optional: where push services can reach you. The site's address when empty.
WEB_PUSH_CONTACT=mailto:owner@example.com
```

Until both keys are set, nothing shows and nothing is sent; Admin → System and `doctor` warn about it, and keys that don't belong together are an error. Keep the private key secret. A new pair ends every subscription: each browser has to be switched on again.

Browsers only take pushes from `https://` sites (and `localhost`). A queue worker sends them; on the `sync` queue they go during the request.

## For staff

The bell-plus button in the admin's top bar switches notifications on for that browser. The browser asks for permission, and the button turns into a ringing bell. Clicking it again switches that browser off. Each browser is switched on by itself, so a laptop and a phone are two.

Which notices come is chosen under **Browser** on Admin → Notifications. Until a person chooses there, the browser shows what the bell shows. A notice's link opens in the admin.

## For visitors

**New posts in your browser** opens a small panel: **Every new post**, or **Only posts with these tags** with the tags of live posts to tick. **Turn on** asks the browser for permission and saves the choice. The same button then reads **Notifications are on**, where the visitor changes the tags or turns it off. No account is needed and nothing about the visitor is kept but the browser's subscription and the tags.

When a post goes live (published by hand, or at its scheduled time), the browsers that want it get one push with its title, the start of its excerpt and its link. It's sent a minute later, after its tags are saved, and only once: publishing it again or editing it sends nothing. Pages and other content types aren't announced.

Staff turn the button off for a site with **Offer new posts to visitors** under Admin → Settings → Browser notifications.

## Subscriptions

Each browser's subscription is kept in `web_push_subscriptions`, per site, for `notices` (a staff member's) or `posts` (a visitor's). Its push address works like a password, so it's never shown:

- A push service that answers 404 or 410 has dropped the subscription: it's removed after that first failed push. Other failures are logged and the browser is kept.
- A staff member's browsers are in their [data export](your-data.md) (the push service's host and dates) and are deleted with their account.
- The same browser switched on twice is one subscription with its latest choice; a browser that signs in as someone else is theirs from then on.

## For developers

- **Sending:** `cms_module_web_push::push::queue(&ids, &Message { title, body, url, tag })` queues one message to the subscriptions `ids`. A newer push with the same `tag` replaces the older one on screen.
- **Notices:** the module listens to `Notice` like the notifications module does, and asks `notices::wants(user, kind, Channel::Push)`. `Channel::Push` is in the kernel, so any module's notice kinds get a Browser box.
- **The worker:** `/web-push/worker.js`, on its own scope (`/web-push/`), so it never handles the site's pages and doesn't touch the web app module's `/sw.js`. It's served on the admin's address too.
- **Crates:** `web-push-native`, pure Rust (no OpenSSL). The request goes out through the framework's HTTP client, so tests use `client::fake()` and can decrypt what was sent with the browser's keys (`modules/web_push/tests/mod.rs`).

## Limits

- A post's push is in the site's main language, not each visitor's.
- Safari on iPhone and iPad takes pushes only for a site added to the home screen (the [web app](web-app.md) module makes that possible).
- There's no list of subscribers in the admin yet, and no push for anything but new posts and notices.
