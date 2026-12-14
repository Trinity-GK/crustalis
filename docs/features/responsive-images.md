# Responsive images

Media-library images are served at the size and format each visitor needs, like @nuxt/image. In page bodies this happens by itself. In Vue pages, `<Image>` does it with sources the server builds. Every address is built on the server, at fixed widths from 320 to 2,560 px, and never upscaled.

## In the admin

There's nothing to do for most sites: copies are made the first time a page asks for them, then kept.

**Prepare sizes.** On **Admin → Media**, **Prepare sizes** ("Make all image sizes for phones, tablets and screens now, so pages load fast.") queues every width and format of every image ahead. Use it after an import, or after changing `IMAGE_FORMATS`, so no visitor waits on a first request. It needs a queue worker and **Upload and manage media**.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `IMAGE_FORMATS` | `webp` | Formats offered ahead of the upload's own: `webp`, `avif,webp`, `avif` or `none` |
| `IMAGE_PROVIDER` | `local` | Who resizes: `local` (`/img` on this server), or with the image_providers module `imgproxy`, `cloudflare`, `imgix` or `bunny` |
| `IMGPROXY_URL`, `IMGPROXY_KEY`, `IMGPROXY_SALT` | | The imgproxy server, and its signing key and salt (hex, as imgproxy takes them) |
| `CLOUDFLARE_IMAGES_URL` | | The Cloudflare zone that resizes, when it isn't the site's own |
| `IMGIX_URL`, `IMGIX_TOKEN` | | The imgix Web Folder source's domain and its secure URL token |
| `BUNNY_URL` | | The bunny.net pull zone with Bunny Optimizer on |

| `IMAGE_FORMATS` | Good for |
| --- | --- |
| `webp` | Most sites: quick to make and decode, and every current browser takes it |
| `avif,webp` | Saving bytes on large photos, at the cost of slower encoding and decoding |
| `avif` | Rarely: other browsers get the upload's own format |
| `none` | Sites whose CDN converts images itself |

After changing `IMAGE_PROVIDER` or `IMAGE_FORMATS`, clear the cache: cached page bodies hold the old `<picture>` markup.

```sh
cargo run -- cache:clear
```

## For developers

**Send sources from a handler.** `Media::sources(max)` returns the `srcset`s up to `max` pixels wide, the placeholder, the size and the focal point; `Media::preset_sources(name)` takes `max` from a preset. Both return `None` for documents. The admin's media list does it like this ([media.rs](../../modules/media/src/admin/media.rs)):

```rust
use cms_kernel::models::{ImageSources, Media};

#[derive(Serialize, TS)]
#[ts(export)]
pub struct MediaItem {
    #[serde(flatten)]
    media: Media,
    sources: Option<ImageSources>,
}

impl MediaItem {
    pub fn new(media: Media) -> Self {
        Self {
            sources: media.preset_sources("thumbnail"),
            media,
        }
    }
}
```

Run `npm run types:generate` after adding the struct, so Vue gets its type.

**Show it in Vue.** `<Image>` works in both bundles. It renders a `<picture>` with a `<source>` for each offered format, then the upload's own format:

```vue
<script setup lang="ts">
import Image from '@modules/media/resources/js/shared/Image.vue';
import type { MediaItem } from '@/shared/types';

defineProps<{ item: MediaItem }>();
</script>

<template>
    <Image v-if="item.sources" :sources="item.sources" :alt="item.alt ?? ''" preset="thumbnail" />
</template>
```

Props: `sources` and `alt` (required), `preset`, `sizes` and `loading` (`lazy` by default; use `eager` for the first image on a page). Other attributes such as `class` go on the `<img>`.

**Presets** are defined once in [image-presets.json](../../modules/media/resources/js/shared/image-presets.json), shared by the server and both bundles. Each has the widest copy (`width`, one of the fixed widths), `sizes`, and Tailwind classes for its shape. `thumbnail`, `content`, `hero` and `og` are built in. Add one there, then use its name in `preset_sources` and `preset`. A `sizes` or `class` on the component adds to or overrides the preset's.

**Placeholders.** Each upload stores a 16 px blurred JPEG as a `data:` URI. `<Image>` shows it behind the image until the image loads. For images uploaded before placeholders existed:

```sh
cargo run -- media:placeholders
```

It only fills in missing ones and skips files it can't read.

**Prepare sizes in code** is the `PrepareImageSizes` job ([modules/media/src/support/image_sizes.rs](../../modules/media/src/support/image_sizes.rs)). Test it directly, and fake the queue around uploads (from [modules/media/tests/image_sizes.rs](../../modules/media/tests/image_sizes.rs)):

```rust
use cms_module_media::support::image_sizes::PrepareImageSizes;
use laravel::queue;

let queue = queue::fake();
app.post("/admin/media/sizes").acting_as(&editor).await.assert_redirect();
queue.assert_pushed_times::<PrepareImageSizes>(2);

app.job(PrepareImageSizes { media: media.clone() })
    .await
    .assert_succeeded();
```

## Limits and gotchas

- `/img` makes only the fixed widths and the offered formats, and answers `404` for others.
- GIFs keep their own format only.
- imgproxy and imgix URLs are signed, so nobody can make the service encode sizes the site doesn't offer. Without the key, or with an unknown provider, the site resizes locally and logs a warning at startup. Bunny Optimizer URLs aren't: limit the pull zone to your hostnames in bunny.net's dashboard.
- Without the image_providers module (`npm run module:remove image_providers`), only `local` is available.
- For Cloudflare, turn on transformations for the zone and limit them to your own origins in Cloudflare's dashboard.
- The provider's origin is added to the content security policy's `img-src`.
- Copies already made in a format you stopped offering stay on the disk until the image is deleted.
- In tests, an image upload without `queue::fake()` encodes every size inline and can time out.

## See also

- [Content → Image providers](../content.md#image-providers), [Configuration → Storage and CDN](../configuration.md#storage-and-cdn), the IMAGE rules in [Business rules](../business-rules.md#pages-content)
- [Focal points and crops](image-framing.md), [Media library](media-library.md)
- [modules/media/src/models/media.rs](../../modules/media/src/models/media.rs), [modules/media/src/support/image_providers.rs](../../modules/media/src/support/image_providers.rs), [modules/image_providers](../../modules/image_providers/src/lib.rs), [modules/media/src/support/responsive_images.rs](../../modules/media/src/support/responsive_images.rs), [modules/media/resources/js/shared/Image.vue](../../modules/media/resources/js/shared/Image.vue)
