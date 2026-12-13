<script setup lang="ts">
import { Head, usePage } from '@inertiajs/vue3';
import { computed } from 'vue';
import Icon from '@/shared/components/Icon.vue';
import PageCards from '@modules/pages/resources/js/site/components/PageCards.vue';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import type { LocalizedPage, PageTag } from '@/shared/types';
import { useI18n } from '@/shared/i18n';

defineProps<{ tag: PageTag; pages: LocalizedPage[] }>();

const { t } = useI18n();

// The feeds module, when it's installed and on, serves each tag's feed.
const page = usePage();
const hasFeed = computed(() => (page.props.modules.feeds as { enabled?: boolean } | undefined)?.enabled === true);
</script>

<template>
    <SiteLayout :title="tag.name">
        <Head v-if="hasFeed">
            <link rel="alternate" type="application/atom+xml" :title="tag.name" :href="`${tag.url}/feed.xml`" />
        </Head>
        <header class="mb-10 flex flex-wrap items-end justify-between gap-4">
            <div>
                <p class="mb-2 flex items-center gap-1.5 text-sm text-muted-foreground">
                    <Icon name="lucide:tag" class="size-4" />
                    {{ t(`Tag`) }}
                </p>
                <h1 class="text-4xl font-semibold tracking-tight text-balance">{{ tag.name }}</h1>
            </div>
            <a
                v-if="hasFeed"
                :href="`${tag.url}/feed.xml`"
                class="flex items-center gap-1.5 text-sm text-muted-foreground hover:text-foreground"
            >
                <Icon name="lucide:rss" class="size-4" />
                {{ t(`Follow in a feed reader`) }}
            </a>
        </header>

        <PageCards :pages="pages" />
    </SiteLayout>
</template>
