# Markdown and blocks

Page and post bodies are Markdown. The server renders them to HTML and passes the result through an allowlist sanitizer, so authors write content, never code. **Blocks** are fenced sections the renderer turns into a hero, a call to action, a gallery, or a block a module adds (a form, a newsletter sign-up).

## In the admin

**Visual or Markdown.** The body field opens in the **Visual** editor: headings, bold, italic, lists, quotes, code and links from its toolbar, and blocks shown as cards with a preview, each edited in a form. **Markdown** shows the text itself, and **Preview** calls the same renderer as the site, so what you see is what visitors get. Both editors write the same Markdown, and each person's choice is remembered in their browser. The field's help lists the Markdown basics: `**bold**`, `_italic_`, `## headings`, `- lists`, `[links](https://…)` and tables. Task lists (`- [ ] item`) and ~~strikethrough~~ work too.

The visual editor writes Markdown its own way (`-` for lists, `*` for emphasis). Before it takes over a body, the server renders the body and what the editor would write, and only if both come out the same does it open the body. A body with something it can't keep, such as a table or raw HTML, opens in **Markdown** instead, unchanged, with a note saying why. Nothing is written back until you make an edit.

**Insert an image.** Press **Insert image** and pick a file from the media library ([Media library](media-library.md)). Images get responsive sizes on the site by themselves ([Responsive images](responsive-images.md)). A document is inserted as a download link. In **Admin → Media**, **Copy Markdown** copies the same snippet for pasting.

**Insert a block.** Press **Insert block** and choose **Hero**, **Call to action**, **Gallery** or a block a module or plugin adds. In the visual editor the block's form opens: fields for its title, text and button (a label and an address), an image picked from the media library, or a gallery's images with captions in order. **Edit** on the card opens it again, and the bin removes it. Behind the form, and in the Markdown editor, a block is a fence like these:

````markdown
```hero
title: Welcome
text: What this site is about.
image: /storage/media/banner/large.png
alt: The harbour at dawn
button: Get in touch | /contact
```

```cta
title: Ready to start?
text: One line on why.
button: Get in touch | /contact
```

```gallery
/storage/media/one/large.png | A caption
/storage/media/two/large.png
```
````

- **Hero** and **call to action** take `key: value` lines: `title`, `text` and `button` (a label, `|`, then the link). The hero also takes `image` and its `alt` text. Leave out any line you don't need.
- **Gallery** takes one image per line, with an optional caption after `|`.

Blocks from installed modules work the same way. The [forms](forms.md) module adds `form`, the [newsletter](newsletter.md) module adds `newsletter`, and the [examples](examples.md) module adds `testimonial`. Any other fence (`rust`, `js`…) stays a code sample.

## Settings

None. The rules are fixed in code.

## For developers

Render Markdown the way the site does with one call. Everything a visitor or API client gets goes through it:

```rust
use cms_module_pages::support::markdown;

let html = markdown::to_safe_html("Hello **world**\n\n<script>alert(1)</script>");
// <p>Hello <strong>world</strong></p>, and the script is gone
```

A module adds a block with `blocks()`. This one, from the examples module, renders a ```` ```testimonial ```` fence:

```rust
use cms_kernel::modules::escape;
use cms_module_pages::hooks::{Block, Fields};

const BLOCKS: &[Block] = &[Block {
    kind: "testimonial",
    render: testimonial,
    classes: &[("figure", &["examples-testimonial"])],
}];

fn testimonial(source: &str) -> String {
    let fields = Fields::parse(source);
    let author = fields
        .get("author")
        .map(|author| format!("<figcaption>{}</figcaption>", escape(author)))
        .unwrap_or_default();

    format!(
        r#"<figure class="examples-testimonial"><blockquote><p>{}</p></blockquote>{author}</figure>"#,
        escape(fields.get("quote").unwrap_or_default())
    )
}
```

Return `BLOCKS` from `fn blocks(&self) -> &'static [Block]` in the module's [page hooks](../modules.md#page-hooks) (`impl PageHooks`, registered in `extend`). Give the visual editor a form for it with `block_types()`; a block without one is edited as its fence's text:

```rust
use cms_module_pages::hooks::{BlockInput, BlockType};

fn block_types(&self) -> Vec<BlockType> {
    vec![
        BlockType::new("testimonial", "Testimonial")
            .icon("i-lucide-quote")
            .field("quote", "Quote", BlockInput::Long)
            .field("author", "Author", BlockInput::Text),
    ]
}
```

Inputs are `Text`, `Long` (a text area; its line breaks become spaces), `Url`, `Image` (picked from the media library) and `Button` (a label and an address, written `Label | /address`). `.help("…")` adds help under the last field, `.images()` makes a gallery-style list of images with captions, and `.example("…")` is what a block without fields starts with. Labels and help are English, translated like the admin's other strings (the module's `lang/ja/admin.json`). Keys the form doesn't know stay in the fence when it's saved. A plugin's blocks get a form from the `key: value` lines of their `example`. The editor reads the list from `GET /admin/block-types`.

 `render` is synchronous and can't read the database: put what it needs in the fence, or in a [page field](content-types.md#module-page-fields). Escape every value. Its output goes through the same sanitizer, which keeps only the classes listed in `classes` (each starting with the module's name and a dash), and attributes named `data-<module>-…`, such as `data-feature_flags-key`, for the module's own script on the site to read. Style the block in the module's `resources/css/site.css`, which the site bundle loads.

## Limits and gotchas

- Raw HTML is mostly stripped: scripts, event handlers, iframes, inline styles and `javascript:` links never survive, even inside a block. The only inputs kept are task-list checkboxes.
- Links get `rel="noopener noreferrer nofollow"`.
- A body can be up to 100,000 characters.
- Videos can't be embedded (no iframes). Link to them instead.
- Once a module is removed, its fences show as code samples.
- Visitors get the rendered HTML, never the Markdown, which may hold comments the sanitizer drops.
- The visual editor has no tables: a body with one stays in the Markdown editor.

## See also

- [Content: Markdown](../content.md#markdown), [Modules: blocks](../modules.md#blocks), PAGE-6 and BLOCK-1 in [Business rules](../business-rules.md#pages-content)
- [modules/pages/src/support/markdown.rs](../../modules/pages/src/support/markdown.rs), [modules/pages/src/support/blocks.rs](../../modules/pages/src/support/blocks.rs), [modules/pages/resources/js/admin/components/MarkdownEditor.vue](../../modules/pages/resources/js/admin/components/MarkdownEditor.vue), [BlockEditor.vue](../../modules/pages/resources/js/admin/components/BlockEditor.vue)
