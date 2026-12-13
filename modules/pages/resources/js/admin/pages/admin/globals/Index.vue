<script setup lang="ts">
import type { TableColumn } from '@nuxt/ui';
import { computed } from 'vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import type { GlobalSummary } from '@/shared/types';

defineProps<{ definedGlobals: GlobalSummary[] }>();

const { t } = useI18n();

const columns = computed<TableColumn<GlobalSummary>[]>(() => [
    { accessorKey: 'name', header: t('Global') },
    { accessorKey: 'filled', header: t('Filled in') },
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
]);
</script>

<template>
    <PageMeta :title="t('Globals')" />

    <p class="mb-4 max-w-3xl text-sm text-muted">
        {{
            t(
                "Details the whole site shares, such as the company's address or the footer text. The site's templates show them wherever they're needed.",
            )
        }}
    </p>

    <UTable :data="definedGlobals" :columns="columns" class="rounded-lg border border-default">
        <template #name-cell="{ row }">
            <ULink :to="`/admin/globals/${row.original.id}/edit`" class="font-medium text-highlighted">{{
                row.original.name
            }}</ULink>
            <p class="font-mono text-xs text-muted">{{ row.original.key }}</p>
        </template>
        <template #filled-cell="{ row }">
            {{ t(':filled of :fields', { filled: String(row.original.filled), fields: String(row.original.fields) }) }}
        </template>
        <template #actions-cell="{ row }">
            <UButton
                icon="i-lucide-pencil"
                color="neutral"
                variant="ghost"
                size="sm"
                :aria-label="t('Edit')"
                :to="`/admin/globals/${row.original.id}/edit`"
            />
        </template>
        <template #empty>
            <div class="space-y-3 py-6 text-center text-sm text-muted">
                <p>{{ t("No globals yet. They're defined in Admin → Content model.") }}</p>
                <UButton
                    v-if="$page.props.auth.permissions.includes('content_model.manage')"
                    :label="t('Define a global')"
                    icon="i-lucide-plus"
                    color="neutral"
                    variant="outline"
                    to="/admin/content-model/globals/create"
                />
            </div>
        </template>
    </UTable>
</template>
