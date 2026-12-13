# Approvals and checks

Two things stand between an edit and the live site. **Approvals** let a role write pages without publishing them: their edits to a live page wait for a publisher. The **Checks** panel lists problems in a page as you type (missing alt text, vague links, links to pages that don't exist), and can block publishing while there are errors.

## In the admin

**As a writer** (a role with `pages.edit` but not `pages.publish`):

1. Edit a draft as usual: drafts save directly. The form tells you "Your role can save drafts; an editor publishes them."
2. Edit a live page and press **Save**. The toast says "Your changes were sent for approval." The live page doesn't change.
3. The editor shows **Changes waiting for approval**, with your **Title**, **Slug**, **Excerpt** and **Body** next to the live ones (**Live** and **Proposed**). Save again to replace your waiting changes, or press **Withdraw** to drop them.

Translations and restored revisions of a live page wait in the same way: one set of changes per page and language.

**As a publisher** (a role with `pages.publish`):

1. **Admin → Overview** lists pages under **Waiting for your approval**. In **Admin → Pages**, they're marked **Awaiting approval**.
2. Open the page. Compare **Live** and **Proposed** in **Changes waiting for approval**.
3. Press **Approve and publish** to put the changes live (the replaced version is kept as a [revision](revisions.md)), or **Reject** to drop them.

**The Checks panel.** The page and post editors list problems a moment after you stop typing, each with a severity (**Error** or **Warning**) and a hint on fixing it. Publishing a page or post with errors asks first: **Publish with errors?**, then **Publish anyway** or **Keep editing**. Warnings never ask. To refuse instead of asking, an admin ticks **Block publishing while the checks find errors** under **Admin → Settings**. Drafts always save.

The core's rules: `image-alt`, `heading-h1`, `heading-skip`, `link-empty`, `link-vague`, `seo-title-length`, `seo-description`, `seo-description-length`, `paragraph-length`, `share-image`, `link-missing` and `link-unpublished`. The table in [Content](../content.md#checks-before-publishing) says what each one finds.

## Settings

| Setting | Where | Effect |
| --- | --- | --- |
| **Block publishing while the checks find errors** | Admin → Settings | The server refuses to publish (a validation error on **Status**) instead of asking. Imports then save such items as drafts |
| `pages.publish` | Admin → Roles | Without it, edits to live pages need approval |

## For developers

Whether a user's edits wait is one policy call. The editor, translations, revision restores and the AI assistant tools all ask it:

```rust
use cms_module_pages::models::PagePolicy;

if user.can(PagePolicy::edits_need_approval, &page).await? {
    // propose instead of saving: PageChange::propose(&page, locale, user.id, proposal)
}
```

Most code should go through the pages module's `support::editing::update` ([editing.rs](../../modules/pages/src/support/editing.rs)), which does this for you and returns whether the save went live or waits. Changes made on someone's behalf, such as by a [plugin](plugins.md#writing-content), go through `editing::update_for_review` instead: it never publishes, and changes to a live page always wait, even from someone who could publish them.

A module adds its own checks with `content_checks`, one of its [page hooks](../modules.md#page-hooks). This one, from the examples module, warns about placeholder text:

```rust
fn content_checks(&self, content: &Content) -> Vec<Problem> {
    content
        .select("p")
        .iter()
        .any(|paragraph| paragraph.text().collect::<String>().to_lowercase().contains("lorem ipsum"))
        .then(|| {
            Problem::warning(
                "examples-placeholder",
                "The body still has placeholder text (lorem ipsum).",
                "Replace it with the real text before publishing.",
            )
        })
        .into_iter()
        .collect()
}
```

`Problem::error` makes publishing ask (or fail, with the setting on). Name rules `<module>-<what>` and translate the message and hint in the module's `lang/<locale>/server.json`. The panel calls `POST /admin/content-checks`; the save runs the same rules on the server.

To try approvals locally, `cargo run -- db:seed demo` adds a writer who needs approval and a change already waiting.

## Limits and gotchas

- Approvals are for pages. On other content types (posts), someone who can't publish may save drafts, but their edits to a live item are refused rather than sent for approval.
- Changes waiting for approval carry the title, slug, excerpt, body and module page fields, and a translation's change carries its translated fields too. Tags, the parent page, the publish time and the search and sharing settings change only when someone who can publish saves.
- Approval checks the slug again. If another page took it in the meantime, the changes keep waiting.
- Saving again replaces waiting changes under a new id, so a publisher only ever approves the version they looked at.
- Links with a language prefix (`/ja/pages/…`) aren't checked by `link-missing`.

## See also

- PAGE-12 and PAGE-13 in [Business rules](../business-rules.md#pages-content); [Content: approval and checks](../content.md#checks-before-publishing)
- [modules/pages/src/models/page_change.rs](../../modules/pages/src/models/page_change.rs), [modules/pages/src/admin/page_change_approvals.rs](../../modules/pages/src/admin/page_change_approvals.rs), [modules/pages/src/support/content_checks.rs](../../modules/pages/src/support/content_checks.rs), [modules/pages/resources/js/admin/components/ContentChecks.vue](../../modules/pages/resources/js/admin/components/ContentChecks.vue)
