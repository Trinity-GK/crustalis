# QR codes

The `qr_codes` module makes QR codes for print: menus on tables, posters, flyers and labels. It works like Bacon QR Code, Endroid QR Code or Simple QrCode, with short addresses on top:

- **A code for a page** leads to a short address, `/q/{code}`, which sends visitors on to the page's address as it is now. A printed code keeps working after the page is renamed or moved.
- **Each code is a campaign.** Visits through a code arrive tagged `utm_source=qr`, `utm_medium=print` and the code's campaign, so [analytics](analytics.md) counts them on their own.
- **A `qr` block** shows a code for any link in a page's body.

Codes are drawn on the server with the `qrcodegen` crate, with medium error correction and a white margin, so they scan on dark pages too.

## Making a code for a page

In the page editor (pages and other content types), the **QR codes** card lists the page's codes. Anyone who may edit the page can:

- **Make a code**, with an optional campaign name (letters, numbers, spaces, `-` and `_`, such as `Table cards`). Without one, the campaign is `qr-{code}`. On a site with several languages, a code can send visitors to one of them; by default it uses the page's own language.
- **Download** it as **SVG**, for print shops and design tools, or **PNG**, about 1200 pixels square.
- **Remove** it. Printed copies then lead nowhere, so the editor asks first.

Codes are seven characters from letters and digits that can't be mistaken for each other (no `0`/`o`, `1`/`l`/`i`), and the address ignores capital letters. A code leads nowhere while its page is a draft or in the trash, and works again once the page is live. Making and removing codes is written to the audit log.

**Admin → Pages → QR codes** lists every code on the site, with its page and campaign, for staff with **See and remove every QR code** (`qr_codes.manage`; admins have it). They can remove any code there.

## The `qr` block

````markdown
```qr
link: /pages/menu
caption: Scan for today's menu
```
````

`link` is a page on this site, which is made into a full address, or an `https://` or `http://` address. The caption is optional. The visual editor offers it as **QR code** in the block menu.

The picture comes from `/qr.svg`, signed with the app key: the site draws codes only for links its own pages hold, so it can't be used to make codes for any link. Rotating `APP_KEY` keeps working through `APP_PREVIOUS_KEYS`. Pages built before a key is removed from those need saving again.

The block's code holds the link itself, so it goes out of date if the page it points at is renamed. For print, use the page's own code from its editor.

## Settings

| Setting | Default | |
| --- | --- | --- |
| `QR_CODES_ENABLED` | `true` | With `false`, there is no editor card, `/q/…` and `/qr.svg` are 404, and a `qr` block isn't drawn. Codes stay in the database. |

`/q/{code}` allows 60 requests a minute per visitor and `/qr.svg` 120. Redirects are temporary (302) and never cached, so a code follows its page however often it moves.

Table: `qr_codes`. Removed with `npm run module:remove qr_codes`, which drops it.
