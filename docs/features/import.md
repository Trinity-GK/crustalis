# Import

The `import` module brings pages, posts and their images over from a WordPress export or a set of Markdown files, and keeps the old addresses working with permanent redirects. Importing the same file again updates what it made instead of adding copies.

## In the admin

1. Open **Admin → Import**.
2. Drop a WordPress export (`.xml`) or a zip of Markdown files (`.zip`) on the upload area, or click to choose one (up to 15 MB).
3. Pick the **Author for unmatched content**: authors are matched to users by email, and anything else is credited to this user (or **No author**).
4. Press **Read the file**. The next page, **What this import will do**, counts the pages, posts, images and redirects, and which are **New** or **Changed**. Nothing has changed yet.
5. Press **Start the import**. It runs from the queue; the page shows ":done of :total imported" while a queue worker runs it, then **What this import did**.

**Recent imports** lists earlier ones with their status (**Waiting to start**, **Queued**, **Running**, **Finished**, **Failed**). Uploads and starts are in the audit log.

Export from WordPress with **Tools → Export → All content**. What comes across, and how a Markdown file's front matter sets its fields, is in [Importing](../importing.md).

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `IMPORT_ENABLED` | `true` | Serve **Admin → Import** and redirect imported content's old addresses. `false` turns both off |

Permission: `import.content` ("Import pages and posts from WordPress or Markdown"; it was `content.import` before the importer became a module, and roles kept their grants). Remove the module with `npm run module:remove import`; its tables (`content_imports`, `content_import_links`, `content_import_redirects`) stay.

Where **Block publishing while the checks find errors** is on ([Site settings](site-settings.md)), an item the checks find errors in is imported as a draft and listed among the import's problems.

## For developers

The same imports run on the command line, at once rather than from the queue, with files up to 50 MB:

```sh
cargo run -- import:wordpress export.xml --dry-run
cargo run -- import:wordpress export.xml --fallback-user=editor@example.com
cargo run -- import:markdown content/              # a folder, searched recursively
cargo run -- import:markdown content.zip --dry-run
```

`--dry-run` prints the summary and changes nothing. `--fallback-user` is the email of the user credited where no author matches.

A Markdown file with front matter:

```markdown
---
title: Getting started
slug: getting-started
status: published
date: 2024-03-01
tags: [Guides, Basics]
description: The first steps.
type: post
author: casey@example.com
---

# Getting started
```

Old addresses (`/?p=12`, `/?page_id=12`, permalinks) are answered by the module's `web_middleware` hook ([src/redirects.rs](../../modules/import/src/redirects.rs)), and only when nothing else on the site matches.

The module has no AI assistant tools.

## Limits and gotchas

- Edits made in the CMS to imported items are overwritten when the same source is imported again.
- A Markdown file is known by its path inside the folder or zip, so moving it makes a new page.
- WordPress trash, revisions, menus, comments and attachments themselves are skipped. Embedded iframes become links (YouTube, Vimeo) or are dropped.
- Images are fetched only from public `http(s)` hosts, with 20 seconds and 10 MB each, and re-encoded like uploads. One that fails is listed; the page is imported without it.
- XML with a `<!DOCTYPE>` is refused. Zip entries are read with limits: 1 MB a file, 100 MB in all, 5,000 files.
- A queued import needs a running queue worker (`npm run dev` starts one locally).

## See also

- [Importing](../importing.md), [Redirects and the 404 log](redirects.md)
- [modules/import/src/console.rs](../../modules/import/src/console.rs), [modules/import/src/importing](../../modules/import/src/importing), [modules/import/src/admin](../../modules/import/src/admin)
