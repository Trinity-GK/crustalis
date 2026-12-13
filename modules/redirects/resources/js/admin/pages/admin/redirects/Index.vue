<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import type { TableColumn } from '@nuxt/ui';
import { computed, ref } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import ListPagination from '@/admin/components/ListPagination.vue';
import ExportButton from '@/admin/components/ExportButton.vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import type { PageMove, Paginated, SiteRedirect } from '@/shared/types';
import LocalTime from '@/shared/components/LocalTime.vue';

const props = defineProps<{ redirects: Paginated<SiteRedirect>; search: string; pageMoves: PageMove[] }>();

const { t } = useI18n();
const search = ref(props.search);

function filter(): void {
    router.get('/admin/redirects', search.value.trim() ? { search: search.value.trim() } : {}, {
        preserveState: true,
        replace: true,
    });
}

const columns = computed<TableColumn<SiteRedirect>[]>(() => [
    { accessorKey: 'from_path', header: t('From') },
    { accessorKey: 'to', header: t('To') },
    { accessorKey: 'hits', header: t('Hits') },
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
]);
</script>

<template>
    <PageMeta :title="t('Redirects')" />
    <ExportButton list="redirects" />
    <PageActions>
        <UButton
            :label="t('404 log')"
            icon="i-lucide-file-question"
            color="neutral"
            variant="outline"
            to="/admin/not-found"
        />
        <UButton :label="t('New redirect')" icon="i-lucide-plus" to="/admin/redirects/create" />
    </PageActions>

    <p class="mb-4 max-w-3xl text-sm text-muted">
        {{
            t(
                'A redirect sends visitors from an address nothing else answers to another page or site. Live pages always win, and renamed pages redirect by themselves.',
            )
        }}
    </p>

    <form class="mb-4 flex flex-wrap items-center gap-2" @submit.prevent="filter">
        <UInput
            v-model="search"
            icon="i-lucide-search"
            :placeholder="t('Search addresses')"
            :aria-label="t('Search addresses')"
            class="w-64"
        />
        <UButton type="submit" :label="t('Search')" color="neutral" variant="outline" />
    </form>

    <UTable :data="redirects.data" :columns="columns" class="rounded-lg border border-default">
        <template #from_path-cell="{ row }">
            <p class="font-mono text-xs break-all text-highlighted">{{ row.original.from_path }}</p>
            <p v-if="row.original.note" class="text-xs text-muted">{{ row.original.note }}</p>
        </template>
        <template #to-cell="{ row }">
            <span class="font-mono text-xs break-all">{{ row.original.to }}</span>
            <UBadge :label="String(row.original.status)" variant="outline" size="sm" class="ms-2" />
        </template>
        <template #hits-cell="{ row }">
            <span>{{ row.original.hits }}</span>
            <p v-if="row.original.last_hit_at" class="text-xs text-muted">
                <LocalTime :value="row.original.last_hit_at" />
            </p>
        </template>
        <template #actions-cell="{ row }">
            <div class="flex justify-end gap-1">
                <UButton
                    icon="i-lucide-pencil"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    :aria-label="t('Edit')"
                    :to="`/admin/redirects/${row.original.id}/edit`"
                />
                <ConfirmDelete
                    :url="`/admin/redirects/${row.original.id}`"
                    :title="t('Remove the redirect from :path?', { path: row.original.from_path })"
                    :description="t('Visitors to that address will get a 404 again.')"
                />
            </div>
        </template>
        <template #empty>
            <p class="py-6 text-center text-sm text-muted">{{ t('No redirects yet.') }}</p>
        </template>
    </UTable>
    <ListPagination :list="redirects" :per-page="50" />

    <section v-if="pageMoves.length" class="mt-8">
        <h2 class="mb-1 text-sm font-semibold text-highlighted">{{ t('Renamed pages') }}</h2>
        <p class="mb-3 text-sm text-muted">
            {{ t('Old addresses of pages, kept automatically. They follow the page wherever it moves.') }}
        </p>
        <ul class="divide-y divide-default rounded-lg border border-default text-sm">
            <li v-for="move in pageMoves" :key="move.fromPath" class="flex flex-wrap gap-2 p-2 font-mono text-xs">
                <span class="break-all">{{ move.fromPath }}</span>
                <span class="text-muted">→</span>
                <span class="break-all">{{ move.to }}</span>
            </li>
        </ul>
    </section>
</template>
