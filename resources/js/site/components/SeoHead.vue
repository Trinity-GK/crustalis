<script setup lang="ts">
// Search and social-sharing tags for every public page, like Nuxt's useSeoMeta. They're rendered on
// the server with the page (SSR), so crawlers and link previews see them without running JavaScript.
import { Head, usePage } from '@inertiajs/vue3';
import { computed } from 'vue';

const props = defineProps<{
    title?: string;
    /** Falls back to the site's tagline. */
    description?: string | null;
    /** Keep the page out of search results (drafts, account pages). */
    noindex?: boolean;
    /** `article` for content pages, `website` otherwise. */
    type?: 'website' | 'article';
    /** A path or URL to the link-preview image; the site's share image (the og_images module's card) by default. */
    image?: string | null;
}>();

const page = usePage();

const base = computed(() => page.props.links.site.replace(/\/$/, ''));
// The canonical address drops the query string, so ?page=2 and tracking parameters don't count as
// separate pages.
const canonical = computed(() => `${base.value}${page.url.split('?')[0]}`);
// Link previews need an absolute address for the image.
const imagePath = computed(() => props.image ?? page.props.site.shareImage ?? '');
// A library image on a bucket or CDN is already absolute.
const image = computed(() =>
    /^https?:\/\//.test(imagePath.value) ? imagePath.value : `${base.value}${imagePath.value}`,
);
// Generated cards are always 1200×630; a chosen image has its own size.
const generated = computed(() => imagePath.value.startsWith('/og/'));
const description = computed(() => (props.description || page.props.site.tagline || '').slice(0, 300));
const fullTitle = computed(() =>
    props.title && props.title !== page.props.appName ? `${props.title} · ${page.props.appName}` : page.props.appName,
);
</script>

<template>
    <Head :title="fullTitle">
        <meta v-if="description" head-key="description" name="description" :content="description" />
        <meta v-if="noindex" head-key="robots" name="robots" content="noindex, nofollow" />
        <link v-if="base && !noindex" head-key="canonical" rel="canonical" :href="canonical" />

        <meta head-key="og:site_name" property="og:site_name" :content="page.props.appName" />
        <meta head-key="og:title" property="og:title" :content="fullTitle" />
        <meta v-if="description" head-key="og:description" property="og:description" :content="description" />
        <meta head-key="og:type" property="og:type" :content="type ?? 'website'" />
        <meta v-if="base" head-key="og:url" property="og:url" :content="canonical" />
        <meta head-key="og:locale" property="og:locale" :content="page.props.locale" />
        <meta v-if="base && imagePath" head-key="og:image" property="og:image" :content="image" />
        <meta v-if="base && generated" head-key="og:image:width" property="og:image:width" content="1200" />
        <meta v-if="base && generated" head-key="og:image:height" property="og:image:height" content="630" />

        <meta
            head-key="twitter:card"
            name="twitter:card"
            :content="base && imagePath ? 'summary_large_image' : 'summary'"
        />
        <meta head-key="twitter:title" name="twitter:title" :content="fullTitle" />
        <meta v-if="description" head-key="twitter:description" name="twitter:description" :content="description" />
    </Head>
</template>
