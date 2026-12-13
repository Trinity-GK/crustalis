<script setup lang="ts">
import { Head, Link, usePage } from '@inertiajs/vue3';
import Icon from '@/shared/components/Icon.vue';
import ModuleSections from '@modules/pages/resources/js/site/components/ModuleSections.vue';
import TypeFields from '@modules/pages/resources/js/site/components/TypeFields.vue';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { Alert, AlertDescription } from '@/site/components/ui/alert';
import type { LocalizedPage, PageAlternate, PageCrumb, PageSeo, PageTag, ShownField } from '@/shared/types';
import { LANGUAGE_NAMES, useI18n } from '@/shared/i18n';
import LocalTime from '@/shared/components/LocalTime.vue';
import Placeholders from '@/shared/components/Placeholders.vue';

const { t, locale } = useI18n();
const shared = usePage();

const props = defineProps<{
    page: LocalizedPage;
    alternates: PageAlternate[];
    ancestors: PageCrumb[];
    tags: PageTag[];
    typeFields: ShownField[];
    bodyHtml: string;
    seo: PageSeo;
    /** Data for the sections modules show under the page, by module name. */
    sections: Record<string, unknown>;
    /** Opened through a shareable preview link. */
    preview: boolean;
}>();

// Only staff ever see a page before its publish time, so this never reaches the cache.
const scheduled =
    props.page.status === 'published' &&
    props.page.published_at !== null &&
    new Date(props.page.published_at) > new Date();

const others = props.alternates.filter((alternate) => alternate.locale !== props.page.locale);

// Search engines want absolute URLs in hreflang links.
function absolute(path: string): string {
    return `${shared.props.links.site.replace(/\/$/, '')}${path}`;
}
</script>

<template>
    <SiteLayout
        :title="seo.title"
        :description="seo.description"
        type="article"
        :noindex="seo.noindex"
        :image="seo.image"
    >
        <Head>
            <link
                v-for="alternate in alternates"
                :key="alternate.locale"
                rel="alternate"
                :hreflang="alternate.locale"
                :href="absolute(alternate.url)"
            />
        </Head>

        <article class="mx-auto max-w-3xl" :lang="page.locale">
            <Alert v-if="preview" class="mb-6 border-amber-500/50">
                <Icon name="lucide:eye" />
                <AlertDescription>{{
                    t(`Preview: this is a draft shared with you. It may change before it's published.`)
                }}</AlertDescription>
            </Alert>
            <Alert v-else-if="page.status === 'draft'" class="mb-6">
                <Icon name="lucide:eye-off" />
                <AlertDescription>{{
                    t(`This page is a draft. Only editors and admins can see it.`)
                }}</AlertDescription>
            </Alert>
            <Alert v-else-if="scheduled" class="mb-6">
                <Icon name="lucide:eye-off" />
                <AlertDescription>
                    <Placeholders
                        :text="t('This page is scheduled for :time. Only editors and admins can see it until then.')"
                    >
                        <template #time>
                            <LocalTime
                                :value="page.published_at!"
                                :options="{ dateStyle: 'long', timeStyle: 'short' }"
                                utc
                            />
                        </template>
                    </Placeholders>
                </AlertDescription>
            </Alert>

            <nav v-if="ancestors.length" :aria-label="t('Breadcrumb')" class="mb-4 text-sm text-muted-foreground">
                <ol class="flex flex-wrap items-center gap-1.5">
                    <li v-for="crumb in ancestors" :key="crumb.url" class="flex items-center gap-1.5">
                        <Link prefetch :href="crumb.url" class="hover:text-foreground">{{ crumb.title }}</Link>
                        <span aria-hidden="true">/</span>
                    </li>
                    <li aria-current="page" class="text-foreground">{{ page.title }}</li>
                </ol>
            </nav>

            <header class="mb-8 border-b pb-8">
                <p v-if="page.published_at" class="mb-2 text-sm text-muted-foreground">
                    <LocalTime :value="page.published_at" :options="{ dateStyle: 'long' }" utc />
                </p>
                <h1 class="text-4xl font-semibold tracking-tight text-balance">{{ page.title }}</h1>
                <p v-if="page.excerpt" class="mt-3 text-xl text-muted-foreground">{{ page.excerpt }}</p>
                <TypeFields :fields="typeFields" place="header" />
                <p v-if="others.length" class="mt-4 flex flex-wrap items-center gap-2 text-sm text-muted-foreground">
                    <Icon name="lucide:languages" class="size-4" />
                    {{ t('Also in') }}
                    <Link
                        prefetch
                        v-for="alternate in others"
                        :key="alternate.locale"
                        :href="alternate.url"
                        :hreflang="alternate.locale"
                        class="text-primary underline-offset-4 hover:underline"
                    >
                        {{ LANGUAGE_NAMES[alternate.locale] ?? alternate.locale }}
                    </Link>
                </p>
            </header>

            <!-- bodyHtml is Markdown rendered and allowlist-sanitized on the server (src/support/markdown.rs). -->
            <!-- eslint-disable-next-line vue/no-v-html -->
            <div class="prose prose-zinc max-w-none dark:prose-invert prose-a:text-primary" v-html="bodyHtml" />

            <TypeFields :fields="typeFields" place="body" />

            <footer v-if="tags.length" class="mt-10 flex flex-wrap items-center gap-2 border-t pt-6 text-sm">
                <Icon name="lucide:tag" class="size-4 text-muted-foreground" />
                <span class="sr-only">{{ t('Tags') }}</span>
                <Link
                    prefetch
                    v-for="tag in tags"
                    :key="tag.url"
                    :href="tag.url"
                    class="rounded-full border px-3 py-1 text-muted-foreground transition-colors hover:border-primary hover:text-foreground"
                >
                    {{ tag.name }}
                </Link>
            </footer>

            <ModuleSections :sections="sections" />
        </article>
    </SiteLayout>
</template>
