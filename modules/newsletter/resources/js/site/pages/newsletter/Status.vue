<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { useI18n } from '@/shared/i18n';

defineProps<{ message: string }>();
const { t } = useI18n();
</script>

<template>
    <SiteLayout :title="t('Newsletter')">
        <h1 class="mb-4 text-3xl font-semibold tracking-tight">{{ t('Newsletter') }}</h1>
        <p class="max-w-xl" role="status">{{ message }}</p>
        <Link href="/" class="mt-6 inline-block underline underline-offset-4">{{ t('Back to the home page') }}</Link>
    </SiteLayout>
</template>
