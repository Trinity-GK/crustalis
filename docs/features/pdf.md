# PDF

The `pdf` module makes PDFs on the server with [Typst](https://typst.app), which runs inside the CMS: there's no headless Chrome to install or keep patched. It works like dompdf, Browsershot or Laravel PDF. It gives you:

- **Printable pages:** a **Download as PDF** link under pages of the types you choose, such as menus, price lists, event programmes and handouts.
- **Documents for other modules:** one function, `cms_module_pdf::render`, that fills a template with data, for receipts, tickets or certificates.

PDFs use the site's fonts and an accent colour. Templates are Typst markup that staff can change in the admin, with a preview, and every save is kept.

## Printable pages

1. Under **Admin → Settings → PDF**, list the content types whose pages get a PDF link, by key and separated by commas, such as `page` or `page, menu`. Leave it empty for none (the default).
2. Each live page of those types shows a **Download as PDF** button under it. The link opens `/pdf/pages/{id}`. A visitor reading a translation gets the PDF in that language.

The PDF has the page's title, its summary, its type's fields (as label and value), and its text. The text keeps headings, lists, tables, quotes, code and images from the media library. The hero, call-to-action and gallery blocks print as their text and images. Other modules' blocks, such as a map or a form, are left out, because paper can't show them. Images from other websites print as their description, as the server never fetches them.

**Kept until it changes.** The first request for a page's PDF builds it and keeps it on the media disk, under `pdf/pages/{id}/`, so it works with S3 too. Later requests get the kept file. The file's name comes from everything in it: the page, its fields, the template, the accent colour and the font. Saving any of those makes the next request build a new PDF, and the old one is deleted then. Only live pages have a PDF. Drafts, pages in the trash and types not chosen get a 404.

Typesetting a page takes well under a second, and at most two run at once. The route allows 30 requests a minute per visitor.

## Templates

**Admin → System → PDF templates** lists the templates the installed modules ship. It needs the `pdf.manage` permission (admins have it). This module ships **Printable page**.

Open a template to change it:

- **The editor** holds its Typst markup. The preview beside it shows the first three pages as you type, filled with the template's sample data. If the markup doesn't typeset, the preview says why and on which line.
- **Save** keeps the markup as a new version, with an optional note on what changed. Markup that doesn't typeset isn't saved. Saves are written to the audit log.
- **Open as PDF** opens the saved template, filled with the sample data, as a PDF in a new tab.
- **Saved versions** lists the last 20 saves. **Restore** saves a copy of an old one, or of the module's own markup, as the newest. History is never rewritten.

### Writing a template

A template is [Typst markup](https://typst.app/docs/). It can read three files:

| File | |
| --- | --- |
| `site.typ` | The site's look. Import it with `#import "site.typ": *`, then start the document with `#show: base.with(title: …)`. It sets the paper size, margins, the site's body and heading fonts, the accent colour, page numbers, and the site's name and address in the header and footer. It also gives you `site-name`, `site-url`, `accent`, `muted`, `body-font` and `heading-font`. |
| `data.json` | The data: `#let data = json("data.json")`. For a printable page it has `title`, `excerpt` (or `none`), `fields` (each a `label` and `value`), `url`, `updated` and `locale`. |
| `body.typ` | A page's text, already in Typst: `#include "body.typ"`. Everything in it is printed as text, so nothing a writer typed runs as Typst. |

Templates can't read anything else, such as files on the server or addresses on the web. Typst stops loops that run too long.

## For module developers

A module ships its own templates and renders them:

```rust
use cms_module_pdf::{PdfHooks, Starter, render};

pub const RECEIPT: Starter = Starter {
    key: "receipt",
    name: "Receipt",
    description: "Sent after a payment.",
    source: include_str!("../resources/typst/receipt.typ"),
    sample: || serde_json::json!({ "number": "R-1001", "total": "€12.00" }),
    sample_markdown: "",
};

impl PdfHooks for Payments {
    fn templates(&self) -> &'static [Starter] {
        &[RECEIPT]
    }
}

// In Module::extend: extensions.add::<dyn PdfHooks>(self);

let pdf: Vec<u8> = render(&RECEIPT, &serde_json::json!({ "number": "R-1042", "total": "€8.50" })).await?;
```

The module depends on `cms-module-pdf` and lists `"requires": ["pdf"]` in its `module.json`. `render` uses the site's saved version of the template if staff changed it. Keys must be unique across modules.

## Settings

| Setting | Default | |
| --- | --- | --- |
| `PDF_ENABLED` | `true` | With `false`, there are no PDF links, no `/pdf/pages/…` and no template admin, and other modules can't render. Saved templates stay in the database. |
| Page types with a PDF link | empty | Under **Admin → Settings → PDF**. Content type keys, separated by commas. |
| Paper size | A4 | A4 or US Letter. |
| Accent colour | `#4f39f6` | Headings and links, as `#rrggbb`. |

The body and heading fonts are the ones chosen under **Settings → Fonts** (the `fonts` module, which this module requires). Typst reads the site's built font files (`npm run build`). With the system font, or before fonts are built, PDFs use Libertinus Serif, which Typst ships.

## Limits

- **Languages.** The site's fonts and Libertinus Serif cover Latin, Greek and Cyrillic scripts. Japanese, Chinese, Korean and other scripts print as empty boxes unless the site's fonts include them.
- **Variable fonts** print at their default weight, with bold made by Typst.
- **Paper only.** Videos, embeds, forms, maps and other interactive blocks are left out.
- Images print at full column width, one after another.

Tables: `pdf_templates`, `pdf_template_versions`. Removed with `npm run module:remove pdf`, which drops them. Kept PDFs stay on the media disk under `pdf/` until you delete them.
