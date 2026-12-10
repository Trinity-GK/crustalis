# Preview links

The `previews` module lets staff share a page's or post's current draft with someone who has no account, such as a client or a reviewer. The link opens the page as it is saved right now, in the site's layout with a "Preview" banner, until it expires or is revoked.

## In the admin

1. Open the page or post in its editor (**Admin → Pages** or **Admin → Posts**).
2. In the **Preview links** panel, choose **Expires after**: **1 day**, **7 days** or **30 days**.
3. Press **Create preview link**.
4. Press **Copy** and send the link. Copy it now: it is not shown again.

The panel lists the links in force, "By <name> on <date>" with when each expires. **Revoke** stops one at once. The panel appears for anyone who may edit the page. Making and revoking links is in the audit log.

The link works for any page or post, whatever its status: it always shows the saved version, so save before sharing a change.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `PREVIEWS_ENABLED` | `true` | Let staff make preview links, and serve them. `false` also stops links already shared |

No permission of its own: whoever may edit the page (its type's edit permission) may share it. Remove the module with `npm run module:remove previews`; its table (`page_previews`) stays.

## For developers

A link looks like `https://example.com/preview/<token>`. The token is 48 random characters; only its SHA-256 hash is stored ([page_preview.rs](../../modules/previews/src/models/page_preview.rs)).

The panel is the module's `editor_panel` hook, shown by its `resources/js/admin/EditorPanel.vue`. It is the reference example of that hook ([module-api.md](../module-api.md)):

```rust
fn editor_panel<'a>(&'a self, page: &'a Page, user: &'a User) -> SectionFuture<'a> {
    Box::pin(async move {
        if !user.can(PagePolicy::update, page).await? {
            return Ok(None);
        }
        Ok(Some(json!({ "previews": admin::page_previews::listed(page.id).await? })))
    })
}
```

Making a link, as a test ([tests/mod.rs](../../modules/previews/tests/mod.rs)):

```rust
app.post(format!("/admin/pages/{}/previews", draft.id))
    .acting_as(&editor)
    .json(json!({ "days": 7 }))
    .await
    .assert_redirect();

app.get(format!("/admin/pages/{}/edit", draft.id))
    .acting_as(&editor)
    .await
    .assert_inertia()
    .has_count("panels.previews.previews", 1);
```

Any `days` other than 1, 7 or 30 is a validation error.

**AI assistant tool** ([mcp](mcp.md)): `preview_link_create` makes a link to a page or post (`id`, `days`) and returns its address. It needs a connection allowed to make changes, and the person must be able to edit the page.

## Limits and gotchas

- A preview is never cached (`Cache-Control: no-store`), is marked `noindex` and is never in the sitemap.
- Wrong, expired, revoked and changed tokens, and links to trashed pages, all get a plain `404`. A link opens only its own page.
- Module page sections (such as comments) aren't shown on a preview.
- Links someone made stop working when their account is deleted.
- Opening links is limited to 60 a minute per visitor.

## See also

- [Content → Preview links](../content.md#preview-links), PREVIEW rules in [Business rules](../business-rules.md#search-engines-and-old-links)
- [modules/previews/src/page_previews.rs](../../modules/previews/src/page_previews.rs), [modules/previews/src/admin/page_previews.rs](../../modules/previews/src/admin/page_previews.rs)
