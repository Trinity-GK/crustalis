# Accessibility

The `accessibility` module checks the site's pages the way `@nuxt/a11y` or an axe-based checker would, from the server. The editor's [content checks](../content.md#checks-before-publishing) look at what an editor is writing; this module looks at every live page as the site renders it, like the [link checker](link-checker.md) does for links, and lists what to fix under **Admin → Accessibility**. It needs the `pages` module.

## What it checks

Each live page and each of its translations, with the body rendered as the site shows it:

| Check | Found | Severity |
| --- | --- | --- |
| Alt text | An image with no alt text, or an empty one. An image marked `role="presentation"` is decoration and passes. | Fix |
| Links | A link with no words: no text, no alt text on an image inside it, no `aria-label` or `title`. | Fix |
| Buttons | A button with no words. | Fix |
| Headings | A second h1 (the title is the page's h1), or a heading that skips a level, such as h2 to h4. | Check |
| Form fields | A field with no `<label>`, `aria-label` or `title`. Hidden fields and buttons don't need one. | Fix |
| Page language | The site's page template, `resources/views/site.html`, must set `<html lang>`. It does unless it's been changed; the screen warns if not. | Fix |

Each problem says what's wrong, which language version it's in, and how to fix it, linked to the page's editor. Pages with problems to fix come first.

## Theme contrast

The screen also checks the site's colours, from the variables in `resources/css/site.css`, in the light theme and the dark one, against WCAG AA (4.5 to 1 for text):

- text, and text on cards
- quiet (muted) text, on the background and on grey
- links (the primary colour on the background)
- button text on the primary colour
- highlighted (accent) text

Each pair shows a sample, its ratio and whether it passes. The stylesheet is built into the app with the rest of the frontend, so a theme change is checked with the next build. Colours are read as `oklch(…)` or `#rrggbb`.

## When it runs

- `accessibility:check` checks every site's live pages every day at `SCHEDULE_ACCESSIBILITY` (`30 4 * * *`, UTC; `off` stops it).
- **Check now** on Admin → Accessibility queues a check of the site.
- Saving a page or a translation, or a page going live at its time, checks that page again at once, so a fix clears it straight away. A page that leaves the site (back to draft, trashed or deleted) loses its problems.

While live pages have problems to fix, the admin overview shows how many, with a link to the list.

## Who sees it

Staff who can view pages (`pages.view`), like Admin → Broken links. **Check now** is limited to two a minute.

## Switching it off

`ACCESSIBILITY_ENABLED=false` stops the checks, removes the overview card and serves Admin → Accessibility as a `404`. `npm run module:remove accessibility` takes it out.
