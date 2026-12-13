<script setup lang="ts">
import PageCards from '@modules/pages/resources/js/site/components/PageCards.vue';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import type { LocalizedPage } from '@/shared/types';
import { useI18n } from '@/shared/i18n';

// The newest items of a content type a module adds (src/http/handlers/content_lists.rs).
defineProps<{ title: string; items: LocalizedPage[] }>();

const { t } = useI18n();
</script>

<template>
    <SiteLayout :title="title">
        <header class="mb-10">
            <h1 class="text-4xl font-semibold tracking-tight text-balance">{{ title }}</h1>
        </header>

        <PageCards v-if="items.length" :pages="items" />
        <p v-else class="text-muted-foreground">{{ t('Nothing here yet.') }}</p>
    </SiteLayout>
</template>
