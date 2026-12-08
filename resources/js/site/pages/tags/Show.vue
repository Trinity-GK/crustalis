<script setup lang="ts">
import Icon from '@/shared/components/Icon.vue';
import PageCards from '@/site/components/PageCards.vue';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import type { LocalizedPage, PageTag } from '@/shared/types';
import { useI18n } from '@/shared/i18n';

defineProps<{ tag: PageTag; pages: LocalizedPage[] }>();

const { t } = useI18n();
</script>

<template>
    <SiteLayout :title="tag.name">
        <header class="mb-10 flex flex-wrap items-end justify-between gap-4">
            <div>
                <p class="mb-2 flex items-center gap-1.5 text-sm text-muted-foreground">
                    <Icon name="lucide:tag" class="size-4" />
                    {{ t(`Tag`) }}
                </p>
                <h1 class="text-4xl font-semibold tracking-tight text-balance">{{ tag.name }}</h1>
            </div>
            <a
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
