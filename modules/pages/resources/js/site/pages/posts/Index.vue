<script setup lang="ts">
import PageCards from '@modules/pages/resources/js/site/components/PageCards.vue';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import type { LocalizedPage } from '@/shared/types';
import { useI18n } from '@/shared/i18n';

defineProps<{ posts: LocalizedPage[] }>();

const { t } = useI18n();
</script>

<template>
    <SiteLayout :title="t('Blog')">
        <header class="mb-10">
            <h1 class="text-4xl font-semibold tracking-tight text-balance">{{ t('Blog') }}</h1>
        </header>

        <PageCards v-if="posts.length" :pages="posts" />
        <p v-else class="text-muted-foreground">{{ t('No posts yet.') }}</p>
    </SiteLayout>
</template>
