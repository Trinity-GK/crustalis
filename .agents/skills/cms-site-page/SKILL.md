---
name: cms-site-page
description: Recipe for adding or changing a public page on the site service of this CMS (Tailwind + the site's UI kit, server-rendered), including SEO tags, caching, prefetching and SSR-safe code. Use for anything public-facing outside /admin.
---

# Adding a public site page

Follow `cms-conventions`. Reference implementations: `modules/pages/src/site/home.rs`, `pages.rs`, `modules/examples/src/site.rs` and their Vue pages in `modules/pages/resources/js/site/pages/` and `resources/js/site/pages/`.

## Scaffold

`npm run make:page -- pricing` creates the handler, the route in `site()`, `resources/js/site/pages/Pricing.vue` and a test. Then `npm run routes:generate`.

## Handler

```rust
use laravel::inertia::{self, Page, props};

use crate::support::seo;

pub async fn show() -> laravel::Result<Page> {
    seo::describe("Pricing", Some("Plans and prices.")).await?;

    let plans = content_cache::remember("pricing", async || load_plans().await).await?;

    Ok(inertia::render("Pricing", props! { plans }))
}
```

- **Title and description on the server** with `seo::describe` (`Pricing · {site name}`, matching `SeoHead.vue`; `seo::hide_from_search()` for previews). Crawlers don't run JavaScript.
- Content derived from pages: wrap in `content_cache::remember(key, ..)`. Keys are invalidated whenever content changes; include the locale in the key when the result is translated.
- Translated content: pick the visitor's language with `i18n::current()` and `LocalizedPage::best(..)`.
- Markdown: `responsive_images::enhance(&markdown::to_safe_html(&source)).await?` and render with `v-html` in a `prose` container. Never `v-html` anything not sanitized on the server.

## Vue page

```vue
<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { Card, CardHeader, CardTitle } from '@/site/components/ui/card';
import { useI18n } from '@/shared/i18n';

defineProps<{ plans: Plan[] }>();
const { t } = useI18n();
</script>

<template>
    <SiteLayout :title="t('Pricing')" :description="t('Plans and prices.')">
        ...
        <Link prefetch href="/register">{{ t('Create an account') }}</Link>
    </SiteLayout>
</template>
```

- Wrap in `<SiteLayout title description>` (canonical, Open Graph, Twitter tags). Add `noindex` for private pages.
- UI components: import `@/site/components/ui/<component>`, which resolves to the kit in `cms.ui.json` (`resources/js/site/ui/<kit>`). Use only the shared components (alert, avatar, badge, button, card, checkbox, dropdown-menu, input, label, separator, sheet) and their shared props so pages work with every kit; see docs/features/ui-kits.md. With shadcn-vue, `npm run shadcn -- add <component>` adds more.
- `<Link prefetch>` for internal links.
- **SSR:** no `window`/`document`/`localStorage` during setup or render; use `onMounted` or `<ClientOnly>` with a `#fallback`. Times: `<LocalTime :value>`; dates: `<LocalTime :value :options="{ dateStyle: 'long' }" utc>`, both `<time datetime>` elements; in a sentence, `<Placeholders>`. `formatDate(value, locale)` only where an element can't go (attributes).
- No inline `style` attributes (CSP); use Tailwind classes.
- Icons: `<Icon name="lucide:house" />` from `@/shared/components/Icon.vue`, bundled at build time (`docs/frontend.md#icons`).

## Check it

- `npm run build:ssr`, start the site with `INERTIA_SSR=true`, and confirm `curl` returns the content and the right `<title>` (server-rendered) and the browser console shows no hydration warnings.
- Test with `.assert_head().title(..)` and `.assert_inertia().component(..)`.

Then run `cms-verify`.
