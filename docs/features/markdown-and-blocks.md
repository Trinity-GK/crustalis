# Markdown and blocks

Page and post bodies are Markdown. The server renders them to HTML and passes the result through an allowlist sanitizer, so authors write content, never code. **Blocks** are fenced sections the renderer turns into a hero, a call to action, a gallery, or a block a module adds (a form, a newsletter sign-up).

## In the admin

**Write.** The body field has **Write** and **Preview** tabs. Preview calls the same renderer as the site, so what you see is what visitors get. The field's help lists the basics: `**bold**`, `_italic_`, `## headings`, `- lists`, `[links](https://…)` and tables. Task lists (`- [ ] item`) and ~~strikethrough~~ work too.

**Insert an image.** Press **Insert image** and pick a file from the media library ([Media library](media-library.md)). Images get responsive sizes on the site by themselves ([Responsive images](responsive-images.md)). A document is inserted as a download link. In **Admin → Media**, **Copy Markdown** copies the same snippet for pasting.

**Insert a block.** Press **Insert block** and choose **Hero**, **Call to action** or **Gallery**. The editor writes a fence like these, which you then edit:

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
use cms_kernel::support::markdown;

let html = markdown::to_safe_html("Hello **world**\n\n<script>alert(1)</script>");
// <p>Hello <strong>world</strong></p>, and the script is gone
```

A module adds a block with `blocks()`. This one, from the examples module, renders a ```` ```testimonial ```` fence:

```rust
use cms_kernel::modules::{Block, Fields, escape};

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

Return `BLOCKS` from the module's `fn blocks(&self) -> &'static [Block]`. `render` is synchronous and can't read the database: put what it needs in the fence, or in a [page field](content-types.md#module-page-fields). Escape every value. Its output goes through the same sanitizer, which keeps only the classes listed in `classes` (each starting with the module's name and a dash).

## Limits and gotchas

- Raw HTML is mostly stripped: scripts, event handlers, iframes, inline styles and `javascript:` links never survive, even inside a block. The only inputs kept are task-list checkboxes.
- Links get `rel="noopener noreferrer nofollow"`.
- A body can be up to 100,000 characters.
- Videos can't be embedded (no iframes). Link to them instead.
- Once a module is removed, its fences show as code samples.
- Visitors get the rendered HTML, never the Markdown, which may hold comments the sanitizer drops.

## See also

- [Content: Markdown](../content.md#markdown), [Modules: blocks](../modules.md#blocks), PAGE-6 and BLOCK-1 in [Business rules](../business-rules.md#pages-content)
- [src/support/markdown.rs](../../src/support/markdown.rs), [src/support/blocks.rs](../../src/support/blocks.rs), [resources/js/admin/components/MarkdownEditor.vue](../../resources/js/admin/components/MarkdownEditor.vue)
