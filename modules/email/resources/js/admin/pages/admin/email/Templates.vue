<script setup lang="ts">
import type { TableColumn } from '@nuxt/ui';
import { usePage } from '@inertiajs/vue3';
import { computed } from 'vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { EmailTemplateRow } from '@/shared/types';

// Server side: modules/email/src/admin/templates.rs.
defineProps<{ templates: EmailTemplateRow[] }>();

const { t } = useI18n();
// The style and sender are module settings, which need `settings.manage`.
const maySetUp = computed(() => usePage().props.auth.permissions.includes('settings.manage'));

const columns = computed<TableColumn<EmailTemplateRow>[]>(() => [
    { accessorKey: 'name', header: t('Name') },
    { accessorKey: 'key', header: t('Key') },
    { accessorKey: 'kind', header: t('Kind') },
    { accessorKey: 'languages', header: t('Languages') },
]);

const kindLabel = (value: string): string =>
    ({ transactional: t('Transactional'), marketing: t('Marketing') })[value] ?? value;
</script>

<template>
    <PageMeta :title="t('Email templates')" />
    <PageActions>
        <UButton
            v-if="maySetUp"
            :label="t('Style and sender')"
            icon="i-lucide-palette"
            color="neutral"
            variant="outline"
            :to="route('admin.module_settings.edit', { module: 'email' })"
        />
        <UButton :label="t('New template')" icon="i-lucide-plus" :to="route('email.admin.templates.create')" />
    </PageActions>

    <p class="mb-4 max-w-3xl text-sm text-muted">
        {{
            t(
                'Templates are written in MJML and use the site’s email style. Marketing email always gets an unsubscribe link.',
            )
        }}
    </p>

    <UTable :data="templates" :columns="columns" class="rounded-lg border border-default">
        <template #empty>{{ t('No templates yet.') }}</template>
        <template #name-cell="{ row }">
            <ULink :to="route('email.admin.templates.edit', { template: row.original.id })" class="font-medium">
                {{ row.original.name }}
            </ULink>
        </template>
        <template #key-cell="{ row }"><code>{{ row.original.key }}</code></template>
        <template #kind-cell="{ row }">{{ kindLabel(row.original.kind) }}</template>
        <template #languages-cell="{ row }">{{ row.original.languages.join(', ') }}</template>
    </UTable>
</template>
