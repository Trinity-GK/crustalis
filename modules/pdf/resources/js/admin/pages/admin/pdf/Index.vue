<script setup lang="ts">
import type { TableColumn } from '@nuxt/ui';
import { computed } from 'vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import LocalTime from '@/shared/components/LocalTime.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { PdfTemplateRow } from '@/shared/types';

// Server side: modules/pdf/src/admin/templates.rs. Each template comes from a module; staff change
// its Typst markup, and the newest save is used.
defineProps<{ templates: PdfTemplateRow[] }>();

const { t } = useI18n();

const columns = computed<TableColumn<PdfTemplateRow>[]>(() => [
    { accessorKey: 'name', header: t('Template') },
    { accessorKey: 'changedAt', header: t('Changed') },
]);
</script>

<template>
    <PageMeta :title="t('PDF templates')" />
    <PageActions>
        <UButton
            :label="t('Settings')"
            icon="i-lucide-settings"
            color="neutral"
            variant="outline"
            :to="route('admin.module_settings.edit', { module: 'pdf' })"
        />
    </PageActions>

    <p class="mb-4 max-w-3xl text-sm text-muted">
        {{
            t(
                'PDFs are typeset on the server with Typst, in the site’s fonts and accent colour. Each template comes from a module; change it here, and every save is kept.',
            )
        }}
    </p>

    <UTable :data="templates" :columns="columns" class="rounded-lg border border-default">
        <template #empty>{{ t('No templates yet.') }}</template>
        <template #name-cell="{ row }">
            <ULink :to="route('pdf.admin.templates.edit', { template: row.original.key })" class="font-medium">
                {{ t(row.original.name) }}
            </ULink>
            <p class="text-sm whitespace-normal text-muted">{{ t(row.original.description) }}</p>
        </template>
        <template #changedAt-cell="{ row }">
            <LocalTime v-if="row.original.changedAt" :value="row.original.changedAt" />
            <span v-else class="text-muted">{{ t('As the module ships it') }}</span>
        </template>
    </UTable>
</template>
