<script setup lang="ts">
import type { TableColumn } from '@nuxt/ui';
import { computed } from 'vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { LANGUAGE_NAMES, useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { SiteDetails } from '@/shared/types';

defineProps<{ rows: SiteDetails[] }>();

const { t } = useI18n();

const columns = computed<TableColumn<SiteDetails>[]>(() => [
    { accessorKey: 'name', header: t('Name') },
    { accessorKey: 'hosts', header: t('Host names') },
    { accessorKey: 'locales', header: t('Languages') },
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
]);
</script>

<template>
    <PageMeta :title="t('Sites')" />
    <PageActions>
        <UButton :label="t('New site')" icon="i-lucide-plus" :to="route('admin.sites.create')" />
    </PageActions>

    <p class="mb-4 max-w-2xl text-sm text-muted">
        {{
            t(
                'Each site has its own pages, menus, settings and languages. Requests pick a site by host name; the default site answers on every host no other site lists.',
            )
        }}
    </p>

    <UTable :data="rows" :columns="columns" class="rounded-lg border border-default">
        <template #name-cell="{ row }">
            <p class="font-medium text-highlighted">
                {{ row.original.name }}
                <UBadge v-if="row.original.is_default" :label="t('Default')" size="sm" variant="subtle" />
            </p>
            <p class="font-mono text-xs text-muted">{{ row.original.key }}</p>
        </template>
        <template #hosts-cell="{ row }">
            <span v-if="row.original.is_default && row.original.hosts.length === 0" class="text-sm text-muted">
                {{ t('Every other host') }}
            </span>
            <span v-else class="font-mono text-sm">{{ row.original.hosts.join(', ') }}</span>
        </template>
        <template #locales-cell="{ row }">
            <span class="text-sm">
                {{
                    row.original.locales.length > 0
                        ? row.original.locales.map((code) => LANGUAGE_NAMES[code] ?? code).join(', ')
                        : t('All')
                }}
            </span>
        </template>
        <template #actions-cell="{ row }">
            <UButton
                icon="i-lucide-pencil"
                color="neutral"
                variant="ghost"
                size="sm"
                :aria-label="t('Edit')"
                :to="route('admin.sites.edit', { site: row.original.id })"
            />
        </template>
    </UTable>
</template>
