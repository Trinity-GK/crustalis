# Content

## Pages

Pages have a title, slug, excerpt, Markdown body and status (`draft` or `published`). Published pages live at `/pages/{slug}`.

- **Nesting:** a page can have a parent page; its address then spells out the chain (`/pages/about/team`) and it shows a breadcrumb trail. Each page stores its full path ([page_paths.rs](../modules/pages/src/support/page_paths.rs)), recomputed whenever a slug or a parent changes, and any older path to a page redirects to the current one. Slugs are unique within a site (each site of a [multi-site](multi-site.md) installation has its own), so the last segment always identifies the page.
- **Scheduling:** a publisher can give a published page a publish time in the future. It stays hidden from visitors until then and goes live by itself; `pages:publish-scheduled` (every minute, `SCHEDULE_PUBLISH`) refreshes the cached lists, menus and sitemap when it does.
- **Tags:** up to 10 per page, typed freely in the editor ([tags.rs](../modules/pages/src/support/tags.rs)). Names are tidied and matched by their address, so `Rust` and `rust` are one tag. A page shows its tags; each tag has a page at `/tags/{slug}` listing its live pages, newest first, and its own feed. Tags change with a direct save; changes sent for approval carry text only (like the parent page and publish time).
- **Feeds** (the `feeds` module, `FEEDS_ENABLED`): `/feed.xml` (Atom) has the 20 newest live pages with their full, sanitized HTML; `/tags/{slug}/feed.xml` has one tag's. Every public page links the site feed in its `<head>`, tag pages their own too. Feeds are cached with the rest of the site.
- **Duplicate:** *Duplicate* (in the list and the editor) makes a draft copy with the same text, parent, tags and translations, and opens it ([page_copies.rs](../modules/pages/src/admin/page_copies.rs)). The copy's slug is the first free `-copy`, `-copy-2`… in each language. The editor copies the saved page, so it asks you to save first.
- **Revisions:** every save snapshots the previous version; the editor lists the last 20 and can restore one.
- **Trash:** deleting moves a page to the trash for 30 days, then `pages:prune` (at `SCHEDULE_PRUNE`, with the kernel's `cms:prune`) removes it for good.
- **Approval:** roles with `pages.edit` but not `pages.publish` can't change a live page directly. Their edits (and translation edits and restores) become a *pending change* that a publisher approves or rejects; the author can withdraw it. Approval re-checks the slug. Drafts are edited directly.
- **Editing together:** the editor shows who else has the page open and warns when one of them saves (see [Realtime](realtime.md)).

## Translations

Each extra language in `APP_LOCALES` gets a tab in the editor. A translation has its own title, slug, excerpt and body and lives at `/{locale}/pages/{path}`, where the path uses the parents' translated slugs where they have them. The [routes module](features/addresses.md) can name languages differently in addresses (`/jp/…`) and give the default language a prefix (`/en/…`). Publishing and the trash follow the original page. The sitemap includes `hreflang` alternates.

## Markdown

Bodies are rendered and sanitized on the server ([markdown.rs](../modules/pages/src/support/markdown.rs), `ammonia` allowlist). Raw HTML and scripts are stripped. The body opens in a **Visual** editor (blocks as cards edited in forms); **Markdown** shows the text and **Preview** calls the same renderer. Both editors write the same Markdown, and a body the visual editor would change (a table, raw HTML) stays in Markdown ([Markdown and blocks](features/markdown-and-blocks.md)).

**Blocks** ([blocks.rs](../modules/pages/src/support/blocks.rs)) are fenced blocks the renderer turns into a hero, a call to action or a gallery; the editor's *Insert block* menu adds them, and modules add their own:

````markdown
```hero
title: Welcome
text: What this site is about.
image: /storage/media/banner/large.png
button: Get in touch | /contact
```

```cta
title: Ready to start?
button: Get in touch | /contact
```

```gallery
/storage/media/one/large.png | A caption
/storage/media/two/large.png
```
````

Every value is escaped, links go through the same URL check as the rest of the page, and the sanitizer lets through only the blocks' own classes, so authors still can't style or script the page. Other fences (`rust`, `js`…) stay code samples.

## Media

Uploads ([media.rs](../modules/media/src/admin/media.rs)) are checked to be real images, re-encoded (metadata stripped) and stored as `original`, `large` and `thumb` under `media/{dir}/`. Each upload gets its own folder, so files are never rewritten and can be cached forever.

- Drop several files on the upload area (or choose them): each is uploaded and checked on its own, and the ones that fail are listed with the reason. Alt text for a batch is added per item afterwards.
- Stored on `MEDIA_DISK` (`public` locally, or `s3` for any S3-compatible store), served from `/storage` or `MEDIA_URL`.
- In page bodies, media-library images get `srcset`, `sizes`, width/height and lazy loading ([responsive_images.rs](../modules/media/src/support/responsive_images.rs)), with WebP or AVIF copies (see **Formats** below).
- In Vue pages, `<Image :sources="item.sources" alt="…">` ([Image.vue](../modules/media/resources/js/shared/Image.vue)) does the same. A handler sends `media.sources(max)`, where `max` is the widest copy the layout needs.
- The editor's image picker inserts them.
- **Documents:** PDF, Word, Excel, PowerPoint, OpenDocument, CSV, text and ZIP files can be uploaded too ([documents.rs](../modules/media/src/support/documents.rs)). The content must match the extension (a `.pdf` has to start like a PDF), and nothing a browser would run (HTML, SVG, scripts) is accepted. They're stored once, as `media/{dir}/{name}.{ext}`, and the editor inserts them as download links.
- Deleting media removes the files, but browsers and any CDN may keep copies for up to a year (they're sent as `immutable`): purge the CDN when you delete something sensitive.

### Image providers

Resized copies come from `IMAGE_PROVIDER` ([image_providers.rs](../modules/media/src/support/image_providers.rs)), like @nuxt/image's providers. `local` is built in; the **image_providers** module (installed by default) adds the image services. Every URL is built on the server, at fixed widths (320 to 2,560 px), never upscaled:

| Provider | Where copies come from | Settings |
| --- | --- | --- |
| `local` (default) | `/img/{directory}/w{width}.{avif\|webp\|ext}` on this server (the upload's own unguessable name; images from before 2.3.2 also answer on `/img/{id}/…`): made on the first request, then kept on `MEDIA_DISK` | none |
| `imgproxy` | A self-hosted [imgproxy](https://imgproxy.net) | `IMGPROXY_URL`, plus `IMGPROXY_KEY` and `IMGPROXY_SALT` (hex), the same values imgproxy runs with |
| `cloudflare` | [Cloudflare image transformations](https://developers.cloudflare.com/images/transform-images/) at `/cdn-cgi/image/…` | `CLOUDFLARE_IMAGES_URL` when another zone resizes; unset, the site's own zone does |
| `imgix` | An [imgix](https://imgix.com) Web Folder source whose base is where media is served (`APP_URL`, or `MEDIA_URL`'s host) | `IMGIX_URL` (the source's domain) and `IMGIX_TOKEN` (its secure URL token) |
| `bunny` | A [bunny.net](https://bunny.net) pull zone with Bunny Optimizer on, whose origin is where media is served | `BUNNY_URL`, the pull zone's address |

- **When copies are made:** with `local`, each copy is made the first time a page asks for it, then kept, so an upload only stores the original, `large` and `thumb`. **Prepare sizes** on the Media page queues every width and format of every image ahead, for a site that wants no visitor to wait on a first request.
- **imgproxy and imgix URLs are signed:** the key never leaves the server, so nobody can make the service encode sizes or images the site doesn't offer. Without the key (or with an unknown provider) the site keeps resizing locally and logs a warning at startup.
- **Bunny Optimizer URLs aren't signed:** anyone can ask the pull zone for other sizes of your images. Limit it to your own hostnames in bunny.net's dashboard.
- **Another provider:** a module can add one by returning it from `MediaHooks::image_providers` ([Media hooks](modules.md#media-hooks)).
- **Cloudflare:** turn on transformations for the zone and limit them to your own origins in Cloudflare's dashboard.
- The provider's origin is added to the content security policy's `img-src`.
- Page bodies are cached with their image URLs, so run `cache:clear` after changing the provider.

**Formats.** `<Image>` and Markdown images are a `<picture>`: a `<source>` for each format `IMAGE_FORMATS` offers, then the upload's own format for browsers that take neither. GIFs keep their own format only.

| `IMAGE_FORMATS` | Offered | Good for |
| --- | --- | --- |
| `webp` (default) | Lossy WebP (quality 80) | Most sites: quick to make, quick to decode, and every current browser takes it |
| `avif,webp` | AVIF, then WebP for browsers without AVIF | Saving bytes on large photos, at the cost of slower encoding (seconds for a large copy) and decoding (noticeable on slow phones) |
| `avif` | AVIF only; other browsers get the upload's format | Rarely: WebP is the better fallback |
| `none` | Only the upload's own format | Sites that serve images through something that converts them itself |

`/img` only makes the formats offered and answers 404 for the others, as for unlisted widths. imgproxy gets a `.webp` or `.avif` extension, Cloudflare and Bunny `format=webp` or `format=avif`, and imgix `fm=webp` or `fm=avif`. Run `cache:clear` after changing it, since cached page bodies hold the old `<picture>`; copies already made in the other format stay on the disk until the image is deleted.

**Placeholders.** Each upload stores a tiny blurred stand-in: the image at 16 px, as a JPEG `data:` URI of a few hundred bytes. `<Image>` shows it behind the image until the image loads. It's an `<img>` rather than a CSS background, so it's in the server-rendered HTML and needs no inline style (the site's CSP allows none, and `img-src` already allows `data:`). Saving a crop remakes it from the cropped image. For images uploaded before placeholders, run `media:placeholders` once; it only fills in missing ones and skips files it can't read.

**Presets.** Named presets are defined once in [image-presets.json](../modules/media/resources/js/shared/image-presets.json): each has the widest copy to offer (`width`, one of the fixed widths), `sizes`, and Tailwind classes for its shape. Use them as `<Image :sources preset="hero">` on either bundle, with `media.preset_sources("hero")` on the server building the `sources`. `thumbnail`, `content`, `hero` and `og` come built in; a `sizes` or `class` on the component adds to or overrides the preset's.

### Focal point and crop

Under **Framing** on an image in **Media**, staff click the picture to set a focal point, or switch to **Crop** and drag a rectangle (free, or held to a ratio such as 16:9). Both are stored on the media record as percentages of the original, and the server clamps them to 0–100 and to a rectangle inside the image at least 1 % on each side. The uploaded file is never cut: clear the crop and the whole image is back.

- **Crops** apply wherever the site resizes: `/img` copies are cut before they're scaled, imgproxy gets `c:{w}:{h}:nowe:{x}:{y}`, Cloudflare `trim=top;right;bottom;left`, imgix `rect=x,y,w,h` and Bunny `crop=w,h,x,y` (pixels of the copy they resize from). The `width`/`height` the site sends are the cropped size, so pages don't jump. The stored `large` copy (and so a Markdown image's fallback `src` link) shows the whole image; the site swaps in a cropped copy for it.
- **The focal point** is `object-position` on `<Image>` wherever CSS crops an image (`object-cover`), set from script because the site's CSP allows no inline styles. It's also imgproxy's gravity (`g:fp:x:y`) and Cloudflare's (`gravity=XxY`), which matter where they fill a box. Inside a crop, it's measured within the crop.
- **Caching:** an image with either setting has a short fingerprint of both in every resized copy's name and URL (`/img/{directory}/w640-{key}.avif`), and `/img` only accepts the current one, so changing them makes new copies rather than serving year-cached old ones. Provider URLs change with the values too, and saving clears the page cache, whose bodies hold the old URLs. Copies made for older framings stay on the disk until the image is deleted.
- The editor shows the stored large copy, never a `blob:` URL, which the admin CSP forbids.

### Folders, search and where files are used

Media can be filed in nested folders ([media_folders.rs](../modules/media/src/admin/media_folders.rs)). **New folder** adds one inside the open folder; the pencil renames it or moves it elsewhere. Names are unique among a folder's siblings (ignoring case) and can't contain `/`, and a folder can't move into itself or a folder inside it. Only an empty folder is deleted, unless **Move what is inside to the parent folder first** is ticked: then its files and folders move up a level (a folder whose name is taken there gets a number, like `Events (2)`). Uploads go into the open folder.

- **Moving files:** tick files (or **Select all**) and pick **Move to…**, or drag them onto a folder in the sidebar; dragging a ticked file carries every ticked one ([media_moves.rs](../modules/media/src/admin/media_moves.rs)).
- **Search and filters** ([media_search.rs](../modules/media/src/support/media_search.rs)): file name, alt text and caption; type (image or document), shape (landscape, portrait, square), file size (under 500 KB, 500 KB–5 MB, over 5 MB), when it was uploaded, and **Unused only**; sorted by newest, oldest, name or size. Without a search or filter a folder lists only its own files; with one it looks through every folder inside it too (from **Media**, the whole library). The folder, search and filters are in the URL, so a reload or shared link opens the same view.
- **Where it's used** ([media_usage.rs](../modules/media/src/support/media_usage.rs), with each module's `MediaHooks::media_uses`, such as the pages module's [media_uses.rs](../modules/pages/src/media_uses.rs)): each file lists the pages and entries whose body (including blocks), translation or module fields point at it, by its `media/{dir}/` path or `/img/{dir}/` address (or `/img/{id}/` for older images), pages that use it as their share image, and settings that hold its address. A file used nowhere is **Unused**. Revisions don't count, so an image only an old revision uses is unused.
- **The media picker** in forms (**Insert image** in the editor, the share image) has the same folders, search and filters, and shows where each file is used. Anyone who can write pages can browse it; folders, moves, uploads and deleting need **Upload and manage media**, and are recorded in the audit log.

## Search

`/search?q=…` (the magnifier in the header) searches live pages: titles first, then excerpts and bodies. Visitors search in their language: matching translations come first, then pages matching in the original language, shown in the visitor's language when translated. Results show a plain-text snippet with the match highlighted, and result pages are `noindex`.

It uses the framework's search with `SEARCH_ENGINE=database` (case-insensitive `LIKE`, no extra service). For typo tolerance or many thousands of pages, switch to Meilisearch or Typesense with environment variables; the code doesn't change, and only live pages are indexed ([page.rs](../modules/pages/src/models/page.rs), [search.rs](../modules/search/src/site.rs)).

## Contact form

`/contact` is a ready-made contact form (link it from a menu), from the `contact` module (installed by default; off with `CONTACT_ENABLED=false`). Messages are kept in an inbox at `/admin/messages` (permission `contact.read`, `messages.read` before it was a module), with unread ones marked, and emailed to Settings → Contact email when one is set; replying to the email answers the sender. Bots are kept out by the honeypot and timing check used on sign-up, and a rate limit ([site.rs](../modules/contact/src/site.rs)).

## Forms

Other forms (a quote request, a newsletter sign-up) are built without code under Admin → Forms, from the `forms` module (`FORMS_ENABLED`, permission `forms.manage`; [modules/forms](../modules/forms)). A form has a name, a slug, fields, a success message and optional notification addresses. Each field has a label, a kind (text, email, long text, number, choice or checkbox), whether it's required, optional help, and for a choice its options, one per line. Each field's key comes from its label when the form is saved. Creating, saving and deleting a form is recorded in the audit log.

A form lives at `/forms/<slug>`. Put it on a page with a `form` block, which shows a button to it:

````markdown
```form
form: quote-request
text: Tell us about your project.
button: Request a quote
```
````

Answers are checked on the server against the form's fields: required fields, valid email addresses and numbers, choices from the list, up to 255 characters of text and 5,000 of long text. Bots are kept out by the same honeypot and timing check as the contact form, and by a rate limit of five a minute per visitor. Submissions land in the same inbox as contact messages, marked with the form's name and showing each answer under its label. They are also emailed to the form's notification addresses. The visitor then sees the form's success message. Removing the module leaves its submissions in the inbox.

## Newsletter

The `newsletter` module (`NEWSLETTER_ENABLED`; [modules/newsletter](../modules/newsletter)) keeps a mailing list and sends campaigns to it. Visitors sign up at `/newsletter`, or from a page with a `newsletter` block, which shows a button to it:

````markdown
```newsletter
text: One email a month with what's new.
button: Subscribe
```
````

Signing up takes double opt-in: the address gets a confirmation link, and only confirmed subscribers get campaigns. The link opens a page with a button, and pressing it confirms, so mail filters that open links can't confirm an address someone else signed up. Each subscriber keeps their language (the site's language when they signed up) and a consent record: when they agreed and where (`/newsletter`, `block`, `account` or `import`). Signing up again never tells anyone whether an address is already on the list. The form has the same honeypot, timing check, optional Turnstile and per-visitor rate limit as the contact form.

Every campaign email has the subscriber's own unsubscribe link and `List-Unsubscribe` and `List-Unsubscribe-Post` headers, so mail apps can unsubscribe in one click. Opening the link shows a button, so a link scanner can't unsubscribe anyone.

Staff with `newsletter.manage` see the subscribers under Admin → Newsletter, filtered by status and tag and searched by email, and tag them. Deleting a subscriber erases them and their consent record. Under Campaigns, they write a campaign in Markdown into one of the email module's marketing templates, for an audience (a language, tags, where and when people signed up), preview it in each language, send themselves a test, then send it now or at a set time. The queue sends `NEWSLETTER_PER_MINUTE` emails (60 by default) a minute, in batches, which can be paused, resumed and cancelled. A campaign counts emails sent, bounced, marked as spam and not sent because the address is suppressed, and the people who unsubscribed with its link. Opens and clicks are counted, with nothing about who, unless the site turns tracking off or up to per person. A campaign pauses itself if too many of its emails bounce. Once sending has started, a campaign can't be edited or deleted. The changes to campaigns, deleting subscribers, and imports and exports are recorded in the audit log ([Newsletter](features/newsletter.md)).

Importing and exporting the list as CSV also needs `newsletter.export`. The export has every subscriber with their consent record. Cells that start with `=`, `+`, `-` or `@` get a leading `'`, so a spreadsheet doesn't run them. An import needs an `email` column and may have `locale`, `status` and `tags`. A row is confirmed only if its status says `confirmed`; otherwise it's pending until the person signs up themselves. Addresses already on the list are skipped.

## Comments

The `comments` module (`COMMENTS_ENABLED`; [modules/comments](../modules/comments)) shows comments under posts, with a form to add one and replies one level deep (answering a reply answers its thread). Under Admin → Settings → Comments, staff with `settings.manage` choose:

- which content types take comments: posts (on by default) and pages (off);
- who may comment: everyone, with guests giving a name and an email address that is never shown, or only signed-in people;
- approval: whether signed-in people whose comments were approved before are approved automatically, or every comment waits for a moderator. Guests always wait: anyone can type someone else's address. An address marked as spam only holds back guests who use it, never the account it belongs to.

Each page's form has a Comments section that follows its type, or turns comments on or off for that page alone. Drafts never take comments.

Comments are a small part of Markdown: paragraphs, emphasis, code, quotes, lists and links. Raw HTML shows as text, headings and images as plain text, and links get `rel="nofollow ugc"`. The form has the same honeypot, timing check and optional Turnstile as the contact form, and a limit of five comments a minute per visitor. A comment from an address that sent spam before is kept as spam without telling the sender.

New comments wait in Admin → Comments for staff with `comments.moderate`, who also get an email for each one (except spam), in their own language. From the queue they approve a comment, mark it as spam, hold an approved one again, or delete it with its replies; each is recorded in the audit log. An approved comment appears at once for everyone reading the page, over the public `comments.<page id>` broadcast channel, so it needs the realtime server; without it, readers see it on their next visit.

## Webhooks

The `webhooks` module (installed by default; off with `WEBHOOKS_ENABLED=false`) adds Admin → Webhooks (permission `settings.manage`), which sends every content change to other services: a static-site rebuild, a search index, a chat channel. Each active webhook gets a `POST` of JSON for `page.created`, `page.updated` (including translations and the trash), `page.deleted` and `page.went_live` (a scheduled page's time came), plus `ping` from **Send a test**:

```json
{
  "id": "0193b2c4-…",
  "event": "page.updated",
  "created_at": "2026-12-12T09:30:00Z",
  "data": { "page": { "id": 4, "title": "About", "slug": "about", "path": "company/about", "status": "published",
                      "live": true, "trashed": false, "published_at": "…", "updated_at": "…",
                      "url": "https://example.com/pages/company/about" } }
}
```

Deliveries come from the queue and are retried five times over about seven hours (30 s, 2 min, 10 min, 1 h, 6 h); the list shows each webhook's latest status. To check a delivery is genuine, recompute the `X-CMS-Signature` header: `t=<unix seconds>,v1=<hex HMAC-SHA256 of "{t}.{raw body}" with the webhook's secret>`, compare in constant time, and refuse times more than a few minutes old. The secret is on the webhook's edit screen (behind password confirmation); **New secret** replaces it.

Webhooks only go to public `https://` addresses: `localhost`, single-label names, `.internal`, private, loopback, link-local (cloud metadata) and other reserved addresses are refused when saved, and again at delivery by a resolver that drops internal IPs, so a name re-pointed later can't reach them either. Redirects aren't followed. See [delivery.rs](../modules/webhooks/src/delivery.rs), and [public_urls.rs](../src/support/public_urls.rs) for the address check.

## Third-party scripts and consent

Admin → Scripts (permission `settings.manage`) adds analytics or marketing scripts from other services by address, such as `https://stats.example.com/script.js`. Under **Also sends data to**, list any other origins the script reports to (one per line), so the content security policy allows them.

While at least one script is active, the site shows a consent banner. Each script loads only for visitors who agree to its category, and nothing loads before they choose. The choice is kept in the `cms_consent` cookie and recorded anonymously (a random ID, the categories and the list's version). The banner comes back when the list changes, and **Privacy choices** in the footer reopens it. With no active scripts, there is no banner and no optional cookie. See [consent.rs](../modules/consent/src/consent.rs).

Scripts run with the page's full access, so add only ones you trust. Prefer self-hosted or privacy-friendly analytics where you can.

## Installing the site

Visitors can install the site as an app from their browser's menu, or with **Add to Home Screen** on a phone. The app's name and description come from Settings, and its icon is the site name's first letter on the brand colours (`/icons/app-512.png`); to change the drawing, edit `app_icon` in [cards.rs](../modules/og_images/src/cards.rs) in the og_images module.

In production, a service worker ([sw.js](../modules/web_app/src/sw.js), from the `web_app` module) shows an offline page when a page can't load. It stores that page and the hashed build files, never pages themselves. To drop everything an older worker stored, bump `VERSION` in it.

## Menus

The site has a main menu (header) and a footer menu, edited at `/admin/menus` by roles with `menus.manage`. Each item links to a CMS page or a URL, has a label per language, an optional icon, and can open in a new tab; arrows reorder items. A top-level item can have a submenu (one level deep), shown as a dropdown in the header and inline in the footer. Page links follow the page: its current slug, the visitor's language version, and they disappear while the page isn't live. Menus are part of the content cache and every site page receives them in the shared `menus` prop ([menus.rs](../src/support/menus.rs)). Until the main menu has items, the header shows a Home link.

## Site settings

Site name, tagline, contact email and footer text are stored in the database and edited at `/admin/settings`, with whether the [checks](#checks-before-publishing) block publishing.

## Page cache

The public site caches the home list (per language), and each page's rendered body and language links ([content_cache.rs](../src/support/content_cache.rs)); the sitemap is built again on the same version. Keys include a content version that any page or translation write bumps, and the build, so changes and deploys show on the next request. Drafts previewed by staff are never cached. Use a shared `CACHE_STORE` (Redis or database) with more than one site container.

## SEO

`/sitemap.xml` (with `hreflang`) and `/robots.txt`. Every public handler sets the `<title>` (`Page · Site name`) and description on the server with `seo::describe` ([seo.rs](../src/support/seo.rs)), so crawlers see them without JavaScript; drafts previewed by staff get `noindex`. Canonical, Open Graph and Twitter tags come from [SeoHead.vue](../resources/js/site/components/SeoHead.vue). Structured data (JSON-LD) is rendered on the server too: `WebSite` and `Organization` on the home page, and an `Article` with dates and a breadcrumb trail on every live page (the [seo module](modules/seo.md), which also serves robots.txt). The [sitemap module](features/sitemap.md) serves `/sitemap.xml`, from every module's public pages, and staff choose what it lists.

Each page (and each content type built on pages, like posts) has an optional **Search and sharing** section in its admin form:

| Setting | Falls back to |
| --- | --- |
| Search title (up to 120 characters) | The page's title |
| Meta description (up to 300 characters) | The excerpt, then the site's tagline |
| Share image (an image from the media library) | The generated `/og/pages/…` card (the og_images module) |
| Hide from search engines | Off. When on, the page gets `noindex` and is left out of the sitemap; visitors can still open it |

`seo::page_seo` works these out and the page's `seo` prop carries them to `SeoHead.vue`. A translation uses its own title and excerpt rather than the original's search title and description, and shares the image and the noindex switch. Changes proposed for approval don't include these settings yet.

## Preview links

With the `previews` module (installed by default; off with `PREVIEWS_ENABLED=false`, which also stops links already shared), staff who may edit a page or post can make a **preview link** to its current draft and choose how long it lasts: 1, 7 or 30 days. Anyone with the link can open `/preview/{token}` without an account and sees the page as it is saved right now, in the site layout with a "Preview" banner. The link is shown once: only a SHA-256 hash of its random 48-character token is stored ([page_preview.rs](../modules/previews/src/models/page_preview.rs)). The form lists the links in force with who made them and when they expire, and each can be revoked.

A preview is never cached (`Cache-Control: no-store`), is marked `noindex` and is never in the sitemap. A link opens only its own page: wrong, expired, revoked and changed tokens, and links to trashed pages, all get a plain 404. Making and revoking links is recorded in the audit log.

## Content calendar

The `calendar` module (installed by default; off with `CALENDAR_ENABLED=false`) adds Admin → Calendar, which shows published pages and entries by day, in a month or a week view, with scheduled ones (published, waiting for their time) highlighted, and a list of the ten most recently published below. It shows only the types the user may view, and can be filtered to one type. Clicking an item opens it in its editor. Someone who may publish an item's type can drag a scheduled item to another day: it keeps its time of day, the old time is kept as a revision, and the move is recorded in the audit log (`page.rescheduled`). Items already live, and times in the past, can't be chosen ([calendar.rs](../modules/calendar/src/admin/calendar.rs), [schedules.rs](../modules/calendar/src/admin/schedules.rs)).

## Broken links

The `link_checker` module (installed by default; off with `LINK_CHECKER_ENABLED=false`) adds Admin → Broken links, which lists links in published pages that lead nowhere, or that moved, with the pages to fix. The check runs every day (`SCHEDULE_LINKS`) and on *Check now*; the overview warns when any are broken. Links within the site are checked against the pages it serves; others are requested (`HEAD`, then `GET`) under a user agent naming the site, never at private addresses, a few hosts at a time with a pause per host (`LINK_CHECK_*` in [Configuration](configuration.md)). A module's own routes aren't known to the checker: list their prefixes in `LINK_CHECK_IGNORE` so links to them are skipped rather than reported. See the LINKS rules in [Business rules](business-rules.md#broken-links).

## Redirects and the 404 log

The `redirects` module (installed by default; off with `REDIRECTS_ENABLED=false`) adds Admin → Redirects, which holds redirects staff add by hand (`redirects.manage`): from a path on the site to another path or another site, permanent or temporary, with a note and a hit count. They only apply where nothing else answers, so a live page is never hidden by one and normal page views cost no lookup ([not_found.rs](../modules/redirects/src/not_found.rs)). Chains, loops and the admin and system paths are refused. Renamed pages' automatic redirects are listed below them, read-only.

Admin → 404 log counts the public paths that answered "not found", without anything about who asked; *Create redirect* turns one into a redirect. See REDIR-1..5 in [Business rules](business-rules.md#redirects-and-the-404-log).

## Checks before publishing

The page and entry editors have a **Checks** panel that lists problems as you type, a moment after the last keystroke. Each has a severity and a hint on fixing it:

| Rule | Severity | Finds |
| --- | --- | --- |
| `image-alt` | Error | Images without alt text |
| `heading-h1` | Warning | An h1 in the body (the title is the page's h1) |
| `heading-skip` | Warning | A heading that skips a level, such as h2 to h4 |
| `link-empty` | Error | Links with no address or no text |
| `link-vague` | Warning | Link text such as "click here", "read more" or 「こちら」 |
| `seo-title-length` | Warning | A search title (or the title) over 60 characters |
| `seo-description` | Warning | No meta description and no excerpt |
| `seo-description-length` | Warning | A description (or excerpt) over 160 characters |
| `paragraph-length` | Warning | Paragraphs over 150 words (300 characters for Japanese, Chinese and Korean) |
| `share-image` | Warning | No share image where there's no generated card. Pages and entries always get one, so this is for content without a card |
| `link-missing` | Error | Links to this site's pages or entries (`/pages/…`, `/blog/…`) that don't exist or are in the trash |
| `link-unpublished` | Warning | Links to pages or entries that aren't live yet |

The rules from `image-alt` to `share-image` are the [content_checks module](modules/content_checks.md) ([rules.rs](../modules/content_checks/src/rules.rs)), installed by default; `CONTENT_CHECKS_ENABLED=false` switches them off. The two link rules at the end are the kernel's ([content_checks.rs](../modules/pages/src/support/content_checks.rs)), since they look up the site's pages. All of them run in Rust on the body as the site renders it, so the panel, the save and anything else that writes content apply the same ones. The panel calls `POST /admin/content-checks`; the editor opens with the saved page's problems in the `checks` prop. Links with a language prefix (`/ja/pages/…`) aren't checked, since translations have addresses of their own. Messages come in the editor's language. Modules add rules of their own with `content_checks()` ([modules.md](modules.md#content-checks)). To find the same kind of problem across every live page at once, with the theme's colour contrast, see the [accessibility module](features/accessibility.md).

Publishing with errors asks for confirmation first; warnings never do. **Block publishing while the checks find errors** under Admin → Settings makes the server refuse instead (a validation error on `status`). Drafts always save. Imports follow the same setting: where it blocks, an item the checks find errors in is imported as a draft and named in the import's problems.

## Old addresses

Renaming a page or translation keeps its old address working: the old slug is stored in `page_redirects` and answers with a `301` to the current address. It works whatever changed the slug (a save, an approved change, a restored revision), because a listener on the model's update records it (the pages module's [listeners.rs](../modules/pages/src/listeners.rs)). Redirects only lead to live pages.
