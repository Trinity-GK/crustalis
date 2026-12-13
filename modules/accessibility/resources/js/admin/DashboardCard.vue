<script setup lang="ts">
import { useI18n } from '@/shared/i18n';

// On the overview while live pages have accessibility errors, for staff who can see pages.
defineProps<{ data: { pages: number } }>();

const { t } = useI18n();
</script>

<template>
    <UAlert
        color="warning"
        variant="subtle"
        icon="i-lucide-accessibility"
        :title="t('Pages with accessibility problems to fix: :count', { count: String(data.pages) })"
        :actions="[{ label: t('Show'), to: '/admin/accessibility', color: 'warning', variant: 'outline' }]"
    />
</template>
