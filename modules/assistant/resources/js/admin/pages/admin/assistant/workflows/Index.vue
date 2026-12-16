<script setup lang="ts">
import type { TableColumn } from '@nuxt/ui';
import { computed } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { AssistantWorkflow } from '@/shared/types';

defineProps<{ workflows: AssistantWorkflow[] }>();

const { t } = useI18n();

const columns = computed<TableColumn<AssistantWorkflow>[]>(() => [
    { accessorKey: 'name', header: t('Name') },
    { accessorKey: 'instructions', header: t('Instructions') },
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
]);
</script>

<template>
    <PageMeta :title="t('Assistant workflows')" />
    <PageActions>
        <UButton :label="t('New workflow')" icon="i-lucide-plus" :to="route('assistant.admin.workflows.create')" />
    </PageActions>

    <p class="mb-4 max-w-2xl text-sm text-muted">
        {{
            t(
                'Instructions you save once and start from the assistant on any admin page. Each runs with the permissions of whoever starts it, and asks them before changing anything.',
            )
        }}
    </p>

    <UTable :data="workflows" :columns="columns" class="rounded-lg border border-default">
        <template #empty>{{ t('No workflows yet.') }}</template>
        <template #instructions-cell="{ row }">
            <span class="line-clamp-2 max-w-xl text-sm whitespace-normal text-muted">
                {{ row.original.instructions }}
            </span>
        </template>
        <template #actions-cell="{ row }">
            <div class="flex justify-end gap-1">
                <UButton
                    icon="i-lucide-pencil"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    :aria-label="t('Edit')"
                    :to="route('assistant.admin.workflows.edit', { assistant_workflow: row.original.id })"
                />
                <ConfirmDelete
                    :url="route('assistant.admin.workflows.destroy', { assistant_workflow: row.original.id })"
                    :title="t('Delete this workflow?')"
                    :description="row.original.name"
                />
            </div>
        </template>
    </UTable>
</template>
