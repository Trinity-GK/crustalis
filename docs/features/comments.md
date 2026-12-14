# Comments

The `comments` module shows comments under posts (and, if you choose, pages), with a form to add one and replies one level deep. New comments wait in a moderation queue, and approved ones appear for everyone reading the page at once.

## In the admin

**Choose who may comment.** Open **Admin → Settings**, choose **Comments** under **Module settings**, then set:

- **Comments on posts** (on by default) and **Comments on pages** (off by default);
- **Who may comment**: **Everyone: guests give a name and email**, or **Only signed-in people**;
- **Approval**: **Approve people whose comments were approved before**, or **Hold every comment for a moderator**.

Press **Save settings**. This needs `settings.manage`.

**Turn comments on or off for one page.** In the page or post form, the **Comments** section has **As set for this content type**, **On** and **Off**.

**Moderate.** Open **Admin → Comments** (needs **Moderate comments**, `comments.moderate`). The queue has **Waiting**, **Approved** and **Spam** tabs. A reply shows the start of the comment it answers. On each comment:

- **Approve** shows it on the page;
- **Spam** hides it and marks the address as spam;
- **Hide again** takes an approved comment back to the queue;
- delete removes it with its replies ("Its replies are deleted with it.").

Moderators also get an email for each new comment that isn't spam, in their own language. Every moderation is in the audit log.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `COMMENTS_ENABLED` | `true` | Show comments and the form, and serve Admin → Comments |
| **Comments on posts** / **Comments on pages** | on / off | Which content types take comments |
| **Who may comment** | Everyone | Guests, or signed-in people only |
| **Approval** | Approve returning commenters | Or hold every comment |
| `BROADCAST_CONNECTION` and `REVERB_*` | | Needed for approved comments to appear without a reload ([Live updates](live-updates.md)) |

Remove it with `npm run module:remove comments`. Its `comments` table stays.

## For developers

Plugins hear `comment.created` and `comment.approved` ([plugin events](plugins.md#events)); events that name a person need the plugin's `people` capability and give it a token instead of the address.

The module shows its thread with the `page_section` hook and its own `resources/js/site/PageSection.vue`, and stores the per-page switch as a page field. Approved comments are broadcast on a public channel:

```rust
#[derive(Event)]
#[event(broadcast(public = "comments.{page_id}", immediately))]
pub struct CommentPublished {
    pub page_id: u64,
    pub comment: CommentView,
}
```

```ts
usePublicRealtime<{ comment: CommentView }>(`comments.${props.data.pageId}`, 'CommentPublished', ({ comment }) => {
    // add it to the list
});
```

Comments are posted as JSON or a form to `POST /comments` with `page_id`, optional `parent_id`, `body` (2–5,000 characters), and for guests `name` and `email`, plus the honeypot's `form_token`. A test from the module:

```rust
let mail = mail::fake();
let moderator = staff_with(&["admin.access", "comments.moderate"]).await?;
let post = Page::factory().published().post().create().await?;

app.post("/comments")
    .json(json!({
        "page_id": post.id,
        "name": "Ada",
        "email": "ada@example.com",
        "body": "Nice *post*.",
        "form_token": form_token(),
    }))
    .await
    .assert_redirect();

mail.assert_queued_where::<NewCommentEmail>(|queued| queued.has_to(&moderator.email));
```

`form_token()` there is an encrypted timestamp from ten seconds ago, so the timing check passes ([modules/comments/tests/mod.rs](../../modules/comments/tests/mod.rs)).

AI assistants get `comments_list` (by status: `pending`, `approved` or `spam`) and `comments_moderate` (set one comment's status). Both need `comments.moderate`; moderating needs a connection allowed to make changes. Scripts do the same over the [API](api.md#for-developers) with a `comments:moderate` token (`GET /api/v1/comments`, `PATCH /api/v1/comments/{id}`).

A person's comments are in their data export and are deleted with their account, replies included ([Your data](your-data.md)).

## Limits and gotchas

- Guests always wait for a moderator: anyone can type someone else's address. An address marked as spam holds back only guests who use it, never the account it belongs to. A comment from a spam address is kept as spam without telling the sender.
- Drafts never take comments.
- Comments are a small part of Markdown: paragraphs, emphasis, code, quotes, lists and links. Raw HTML shows as text, headings and images as plain text, and links get `rel="nofollow ugc"`.
- Five comments a minute per visitor, with the same honeypot, timing check and optional Turnstile as the contact form.
- Without the realtime server, readers see an approved comment on their next visit.

## See also

- [Content → Comments](../content.md#comments)
- [modules/comments/src/lib.rs](../../modules/comments/src/lib.rs), [modules/comments/src/site.rs](../../modules/comments/src/site.rs), [modules/comments/src/admin.rs](../../modules/comments/src/admin.rs), [modules/comments/src/tools.rs](../../modules/comments/src/tools.rs)
