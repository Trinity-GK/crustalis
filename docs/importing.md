# Importing content

Pages and posts can come from WordPress or from Markdown files, with the `import` module (installed by default; off with `IMPORT_ENABLED=false`, removed with `npm run module:remove import`). Both work the same way:

1. The file is read and summarised (the **dry run**): how many pages and posts, how many are new or will be updated, how many images and old addresses. Nothing changes yet.
2. The import runs, from the queue when started in the admin.
3. Every item is remembered by where it came from, so importing the same file again **updates** what it made instead of adding copies. Edits made here in the meantime are overwritten by the source.

## In the admin

**Admin → Import** (`/admin/imports`) is for roles with the `import.content` permission (admins have it; it was `content.import` before the importer became a module, and roles kept their grants). Upload a WordPress export (`.xml`) or a zip of Markdown files (`.zip`), up to 15 MB, and choose who is credited for content whose author isn't a user here. An import belongs to the site it was uploaded on. It publishes only what its importer may publish (the rest is imported as drafts), leaves pages an earlier import brought in alone when the importer may not edit (or publish) them, and credits other people only when an admin runs it; anyone else's import is credited to them. The next page shows the summary; **Start the import** queues it, and the page shows its progress while a `queue:work` process runs it. Uploads and starts are in the audit log.

## On the server

```sh
laravel import:wordpress export.xml --dry-run
laravel import:wordpress export.xml --fallback-user=editor@example.com
laravel import:markdown content/            # a folder (searched recursively)
laravel import:markdown content.zip --dry-run
```

The commands run the import right away instead of queueing it, and take files up to 50 MB.

## WordPress

Export from **Tools → Export → All content**. What comes across:

| WordPress | Here |
| --- | --- |
| Pages | Pages, nested under their parent page |
| Posts | The posts content type |
| Title, slug, excerpt | The same; a slug with characters other than `a–z`, `0–9` and `-` is tidied, and one already taken gets `-2`, `-3`… |
| Published, scheduled | Published, with the original date (a future date stays scheduled) |
| Drafts, pending, private | Drafts |
| Categories and tags | Tags (except "Uncategorized"), up to 10 per page |
| Author | The user with the same email address, else the fallback user |
| Featured image | Downloaded into the media library and used as the share image |
| Images in the text | Downloaded into the media library; their addresses in the text point at the copies |
| `/?p=12`, `/?page_id=12`, permalinks | Permanent redirects to the new pages |

Trashed items, revisions, attachments themselves, menus and comments are skipped.

The body is converted from HTML to Markdown. It is cleaned first: scripts, styles, forms, inline event handlers and `javascript:` links are removed, and WordPress shortcodes such as `[caption]` lose their tags but keep their content. Pages allow no iframes, so YouTube and Vimeo embeds become links to the video and other iframes are dropped.

Old addresses are answered only when nothing else on the site matches them, and `/?p=` and `/?page_id=` only on the home page. A redirect leads only to a published page.

## Markdown

Any `.md` or `.markdown` file in the folder or zip, ignoring names starting with `.` or `_`. Front matter between `---` lines sets the fields; without it the file name is the slug and the title:

```markdown
---
title: Getting started
slug: getting-started
status: published        # or draft (the default when `draft: true`)
date: 2024-03-01         # or a full time, 2024-03-01T09:00:00Z
tags: [Guides, Basics]   # or a list of `- name` lines
description: The first steps.   # the page's search description
type: post               # optional; pages otherwise
author: casey@example.com
---

# Getting started
```

A file is known by its path inside the folder or zip, so moving it makes a new page. Images with full `http(s)://` addresses are downloaded like WordPress's.

## Limits and safety

- **XML:** read by a streaming parser that never loads a DTD, and any file with a `<!DOCTYPE>` is refused, so external entities (XXE) and entity expansion can't be used.
- **Zip:** each entry is read with a limit, never trusting the sizes the archive claims: 1 MB a file, 100 MB in all, 5,000 files. Paths that climb out of the archive are skipped.
- **Images:** only `http://` and `https://` addresses on public hosts are fetched: names and addresses pointing at this machine or a private network (including cloud metadata addresses) are refused, through the same resolver as webhooks, and redirects aren't followed. Each download has 20 seconds and 10 MB, and is decoded and re-encoded like an upload. An image that fails is listed on the import with the reason; the page is imported without it.
- **Uploads** wait on the `local` disk until their import has run, then are deleted.
