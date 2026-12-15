<script setup lang="ts">
import ReportButton from '@/site/components/ReportButton.vue';
import { useI18n } from '@/shared/i18n';

// Under a member's entry, from the submissions module's `page_section` (modules/submissions/src/lib.rs):
// readers see a member wrote it, not staff, and can report it.
defineProps<{ data: { id: number } }>();

const { t } = useI18n();
</script>

<template>
    <aside class="mt-10 flex flex-wrap items-center gap-3 border-t pt-4 text-sm text-muted-foreground">
        <span>{{ t(`Written by a member of this site.`) }}</span>
        <ReportButton module="submissions" kind="entry" :subject-id="data.id" />
    </aside>
</template>
