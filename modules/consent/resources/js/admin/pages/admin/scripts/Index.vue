<script setup lang="ts">
import type { TableColumn } from '@nuxt/ui';
import { computed } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { ThirdPartyScript } from '@/shared/types';

defineProps<{ scripts: ThirdPartyScript[] }>();

const { t } = useI18n();

const columns = computed<TableColumn<ThirdPartyScript>[]>(() => [
    { accessorKey: 'name', header: t('Name') },
    { accessorKey: 'category', header: t('Category') },
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
]);
</script>

<template>
    <PageMeta :title="t('Scripts')" />
    <PageActions>
        <UButton :label="t('New script')" icon="i-lucide-plus" :to="route('consent.admin.create')" />
    </PageActions>

    <p class="mb-4 max-w-2xl text-sm text-muted">
        {{
            t(
                'Analytics and marketing scripts from other services. The site asks visitors first, and loads each only for those who agree to its category.',
            )
        }}
    </p>

    <UTable :data="scripts" :columns="columns" class="rounded-lg border border-default">
        <template #name-cell="{ row }">
            <div>
                <p class="font-medium text-highlighted">
                    {{ row.original.name }}
                    <UBadge
                        v-if="!row.original.active"
                        :label="t('Paused')"
                        size="sm"
                        variant="subtle"
                        color="neutral"
                    />
                </p>
                <p class="font-mono text-xs text-muted">{{ row.original.url }}</p>
            </div>
        </template>
        <template #category-cell="{ row }">
            <UBadge
                :label="row.original.category === 'analytics' ? t('Analytics') : t('Marketing')"
                variant="outline"
                size="sm"
            />
        </template>
        <template #actions-cell="{ row }">
            <div class="flex justify-end gap-1">
                <UButton
                    icon="i-lucide-pencil"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    :aria-label="t('Edit')"
                    :to="route('consent.admin.edit', { third_party_script: row.original.id })"
                />
                <ConfirmDelete
                    :url="route('consent.admin.destroy', { third_party_script: row.original.id })"
                    :title="t('Remove the :name script?', { name: row.original.name })"
                    :description="
                        t('This can\'t be undone. To stop it for a while instead, edit it and switch it off.')
                    "
                />
            </div>
        </template>
        <template #empty>
            <p class="py-6 text-center text-sm text-muted">
                {{ t('No scripts. Visitors see no consent banner and get no third-party cookies.') }}
            </p>
        </template>
    </UTable>
</template>
