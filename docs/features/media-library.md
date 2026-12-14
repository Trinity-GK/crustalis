# Media library

The media library holds the site's images and documents. Images are checked, re-encoded without their metadata and stored in their own folder, so a file is never rewritten and can be cached for a year. Pages use them through the editor's **Insert image**, the share image picker and `<Image>` in Vue ([Responsive images](responsive-images.md)).

It's the `media` module ([its page](../modules/media.md)), which the pages module requires. The `blog` and `site` presets include it; the kernel alone (`minimal`) has no media library.

## In the admin

**Upload files**

1. Open **Admin → Media**. Open a folder first if the files belong in one: uploads go into the open folder.
2. Drop files on **Drop files here or click to choose**, or click it to pick them. Several files at once are fine: each is uploaded and checked on its own ("Uploading :current of :total…"), and the ones that fail are listed with the reason.
3. Add **Alt text** (describe the image, or name the document) and a **Caption** on each file afterwards. For a batch, alt text is added per file once they're uploaded.

**Use a file in a page.** **Copy Markdown** on a file copies the Markdown for it ("Paste it into a page body."). In the page editor, **Insert image** opens the media picker, with the same folders, search and filters. Documents are inserted as download links.

**Folders**

- **New folder** adds one inside the open folder. The pencil (**Rename or move folder**) renames it or moves it under another folder (**Inside**, or **Media (top level)**).
- **Delete folder** only deletes an empty folder, unless you tick **Move what is inside to the parent folder first**.
- To move files, tick them (or **Select all**) and pick **Move to…**, or drag them onto a folder in the sidebar. Dragging a ticked file carries every ticked one.

**Search and filter.** The bar searches the file name, alt text and caption, and filters by **Type** (**Images**, **Documents**), **Shape** (**Landscape**, **Portrait**, **Square**), **File size** (**Under 500 KB**, **500 KB to 5 MB**, **Over 5 MB**), **Uploaded** (**Today**, **This week**, **This month**, **This year**), **Unused only** and **Missing alt text** (images nobody has described yet, which screen readers can't read out). When nothing matches, **Clear filters** shows the folder again. **Sort** orders by newest, oldest, name or size. Without a search or filter a folder shows only its own files; with one it looks through every folder inside it. The view is in the address, so a reload or a shared link opens the same one.

**Where a file is used.** Each file says **Used in:** with a link to each page, or **Not used**: pages and entries whose body, translation or module fields point at it, pages using it as their share image, and settings holding its address. Check this before deleting.

**Delete a file.** The bin asks first and names the pages that use it: they then show a broken image, or their links to a document stop working.

**Prepare sizes** and **Framing** are covered in [Responsive images](responsive-images.md) and [Focal points and crops](image-framing.md).

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `MEDIA_DISK` | `public` | Where uploads go: `public` (this server's `storage/`) or `s3` for any S3-compatible store |
| `MEDIA_URL` | | Public address of media on a bucket or CDN; added to the content security policy |
| `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `AWS_DEFAULT_REGION`, `AWS_BUCKET`, `AWS_ENDPOINT`, `AWS_URL`, `AWS_USE_PATH_STYLE_ENDPOINT` | | The `s3` disk |

Permissions: **Upload and manage media** (`media.manage`, under **Media** in Admin → Roles) for uploads, folders, moves and deleting. Anyone who can edit or create pages may browse the picker. AI assistants with `media.manage` list files and edit alt text and captions (`media_list`, `media_update`).

## For developers

**Uploading from code.** `cms_module_media::support::uploads::upload(&user, name, bytes, alt, folder_id)` adds a file as Admin → Media does: it checks the person may manage the library, recognises documents by their content, saves images again without their metadata, and records the upload in the audit log. A file it can't take is invalid input on `file`. The [API](api.md#for-developers)'s `POST /api/v1/media` uses it.

A media record knows its files and addresses. `urls()` gives the stored copies; images also have responsive sources ([Responsive images](responsive-images.md)):

```rust
use cms_module_media::models::Media;

let media = Media::first_where(Media::original_name.eq("photo.png")).await?.unwrap();
let urls = media.urls();          // original, large, thumb
let path = media.path("original"); // the file on MEDIA_DISK
```

An upload in a test, with object storage faked (from [modules/media/tests/storage.rs](../../modules/media/tests/storage.rs)). A module that uses media depends on `cms-module-media` and requires `media`; what it adds to the library (the places that use files, image services) goes through `MediaHooks` ([Media hooks](../modules.md#media-hooks)). Wrap image uploads in `queue::fake()`, or the job that makes the sizes runs inline:

```rust
use laravel::http::client::Attachment;
use laravel::{queue, storage};

let _queue = queue::fake();
let bucket = storage::fake("s3")?;
let editor = User::factory().editor().with_two_factor().create().await?;

app.post("/admin/media")
    .acting_as(&editor)
    .form([("alt", "A photo")])
    .attach("file", Attachment::fake_image("photo.png", 1600, 900))
    .await
    .assert_redirect();

let media = Media::first_where(Media::original_name.eq("photo.png")).await?.unwrap();
bucket.assert_exists(&media.path("original")).await;
```

## Limits and gotchas

- Images must decode as JPEG, PNG, GIF or WebP: at most 10 MB, 12,000 px a side and 40 megapixels.
- Documents: PDF, Word, Excel, PowerPoint, OpenDocument, CSV, text and ZIP, up to 10 MB. The content must match the extension. HTML, SVG and scripts are refused.
- Folder names are unique among their siblings (ignoring case) and can't contain `/`. A folder can't move into itself or a folder inside it.
- Revisions don't count as uses: an image only an old revision uses is **Not used**.
- Deleted files are removed from the disk, but browsers and CDNs may keep copies for up to a year, since media is sent as `immutable`. Purge the CDN when you delete something sensitive.
- On a [multi-site](multi-site.md) installation a file is either a site's own or shared with every site (`media.site_id` is null). Each site's library shows its own files and the shared ones, and another site's own files can't be changed or deleted. The site's **Share the media library** choice (`sites.shared_media`, on by default) decides which new uploads get.

## See also

- [Content → Media](../content.md#media) and the MEDIA rules in [Business rules](../business-rules.md#media-settings-and-seo)
- [modules/media/src/admin/media.rs](../../modules/media/src/admin/media.rs), [media_folders.rs](../../modules/media/src/admin/media_folders.rs), [media_moves.rs](../../modules/media/src/admin/media_moves.rs), [support/media_search.rs](../../modules/media/src/support/media_search.rs), [support/media_usage.rs](../../modules/media/src/support/media_usage.rs), [support/documents.rs](../../modules/media/src/support/documents.rs), [support/uploads.rs](../../modules/media/src/support/uploads.rs), [hooks.rs](../../modules/media/src/hooks.rs)
- [modules/media/resources/js/admin/pages/admin/media/Index.vue](../../modules/media/resources/js/admin/pages/admin/media/Index.vue)
