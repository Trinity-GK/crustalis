<script setup lang="ts">
import { useI18n } from '@/shared/i18n';

// On the overview while published pages have broken links, for staff who can see pages.
defineProps<{ data: { broken: number } }>();

const { t } = useI18n();
</script>

<template>
    <UAlert
        color="warning"
        variant="subtle"
        icon="i-lucide-unlink"
        :title="t(':count broken links in published pages', { count: String(data.broken) })"
        :actions="[{ label: t('Show'), to: '/admin/links', color: 'warning', variant: 'outline' }]"
    />
</template>
