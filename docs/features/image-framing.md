# Focal points and crops

Framing tells the site which part of an image matters. A **focal point** keeps that part in view wherever the layout cuts the image to fit a box. A **crop** cuts every resized copy to a rectangle. Neither changes the uploaded file: clear them and the whole image is back.

## In the admin

1. Open **Admin → Media** and find the image.
2. Press **Framing**. The dialog is titled **Focal point and crop**.
3. For a focal point, stay on **Focal point** and click the part of the picture that should stay in view. The dialog shows it as "Focal point: :x% across, :y% down". Without one, the centre is used.
4. For a crop, switch to **Crop** and drag a rectangle. **Aspect ratio** holds it to `1:1`, `4:3`, `3:2`, `16:9`, `3:4`, `2:3` or `9:16`, or leave it **Free**.
5. Press **Save**. **Clear crop** and **Clear focal point** remove them.

Saving clears the page cache, so pages show the new framing on the next request.

## Settings

Framing has no settings of its own. How a crop reaches the resized copies depends on `IMAGE_PROVIDER` ([Responsive images](responsive-images.md#settings)).

## For developers

Both are stored on the media record as percentages of the original. The server clamps them to 0–100, and a crop to a rectangle inside the image at least 1 % on each side. A crop covering the whole image is stored as no crop.

Where they take effect:

| Where | Crop | Focal point |
| --- | --- | --- |
| `local` provider (`/img/{directory}/…`) | The copy is cut before it's scaled | — |
| imgproxy | `c:{w}:{h}:nowe:{x}:{y}` | `g:fp:x:y` |
| Cloudflare | `trim=top;right;bottom;left` | `gravity=XxY` |
| imgix | `rect=x,y,w,h` | — (images are only scaled) |
| Bunny Optimizer | `crop=w,h,x,y` | — |
| `<Image>` | `width`/`height` are the cropped size | `object-position`, set from script |

The focal point reaches Vue as `sources.position` (CSS `object-position`, such as `30% 70%`). `<Image>` applies it through the CSSOM rather than a `style` attribute, because the site's content security policy allows no inline styles. It only shows where CSS crops the image, so pair it with a preset or class that uses `object-cover`:

```vue
<Image :sources="item.sources" :alt="item.alt ?? ''" preset="hero" />
```

The `hero`, `thumbnail` and `og` presets use `object-cover` ([image-presets.json](../../modules/media/resources/js/shared/image-presets.json)).

**Cache fingerprints.** An image with either setting has a short fingerprint of both in every resized copy's name and address (`/img/{directory}/w640-{key}.webp`). `/img` only accepts the current one, so changing the framing makes new copies instead of serving year-cached old ones. Provider URLs change with the values too.

## Limits and gotchas

- The stored `large` copy, and so a Markdown image's fallback `src`, shows the whole image. The site swaps in a cropped copy through `srcset`.
- Copies made for older framings stay on the disk until the image is deleted.
- Inside a crop, the focal point is measured within the crop.
- The dialog shows the stored large copy, never a `blob:` URL, which the admin's policy forbids.
- Saving a crop remakes the blurred placeholder from the cropped image.

## See also

- [Content → Focal point and crop](../content.md#focal-point-and-crop)
- [modules/media/src/admin/media_framing.rs](../../modules/media/src/admin/media_framing.rs), [modules/media/src/models/media.rs](../../modules/media/src/models/media.rs), [modules/media/src/support/image_providers.rs](../../modules/media/src/support/image_providers.rs)
- [modules/media/resources/js/admin/components/MediaFraming.vue](../../modules/media/resources/js/admin/components/MediaFraming.vue), [modules/media/resources/js/shared/Image.vue](../../modules/media/resources/js/shared/Image.vue)
