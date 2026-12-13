<script setup lang="ts">
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { router, usePage } from '@inertiajs/vue3';
import type { TableColumn } from '@nuxt/ui';
import { computed, ref } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import { useSiteUrl } from '@/admin/lib/site';
import { route } from '@/shared/routes';
import type { CmsPage, Paginated, PageStatus } from '@/shared/types';
import { useI18n } from '@/shared/i18n';
import LocalTime from '@/shared/components/LocalTime.vue';

const props = defineProps<{
    pages: Paginated<CmsPage>;
    trashed: number;
    awaitingApproval: number[];
    filters: { search: string; status: PageStatus | null; show: string | null };
    canPublish: boolean;
}>();

const { t, locale } = useI18n();
const siteUrl = useSiteUrl();
const may = (permission: string) => usePage().props.auth.permissions.includes(permission);

const search = ref(props.filters.search);
// One select for the status and the two views across it: scheduled, and waiting for approval.
const status = ref<string>(props.filters.show ?? props.filters.status ?? 'all');

const statuses = computed(() => [
    { label: t('All statuses'), value: 'all' },
    { label: t('Draft'), value: 'draft' },
    { label: t('Published'), value: 'published' },
    { label: t('Scheduled'), value: 'scheduled' },
    { label: t('Awaiting approval'), value: 'awaiting' },
]);

function statusQuery(): Record<string, string> {
    if (status.value === 'all') return {};
    return ['scheduled', 'awaiting'].includes(status.value) ? { show: status.value } : { status: status.value };
}

function isScheduled(page: CmsPage): boolean {
    return page.status === 'published' && page.published_at !== null && new Date(page.published_at) > new Date();
}

function filter(): void {
    router.get(
        '/admin/pages',
        { ...(search.value ? { search: search.value } : {}), ...statusQuery() },
        { preserveState: true, preserveScroll: true, replace: true },
    );
}

// A draft copy with the same text, parent, tags and translations; the editor opens on it.
function duplicate(id: number): void {
    router.post(route('pages.admin.page_copies.store', { page: id }));
}

function pageUrl(page: number): string {
    const query = new URLSearchParams({ page: String(page), ...statusQuery() });
    if (search.value) query.set('search', search.value);
    return `/admin/pages?${query}`;
}

const columns = computed<TableColumn<CmsPage>[]>(() => [
    { accessorKey: 'title', header: t('Title') },
    { accessorKey: 'slug', header: t('Slug') },
    { accessorKey: 'status', header: t('Status') },
    { accessorKey: 'updated_at', header: t('Updated') },
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
]);
</script>

<template>
    <PageMeta :title="t('Pages')" />
    <PageActions>
        <UButton
            :label="t('Trash (:count)', { count: trashed })"
            icon="i-lucide-trash"
            color="neutral"
            variant="outline"
            to="/admin/pages/trash"
        />
        <UButton :label="t('New page')" icon="i-lucide-plus" to="/admin/pages/create" />
    </PageActions>

    <form class="mb-4 flex flex-wrap items-center gap-2" @submit.prevent="filter">
        <UInput v-model="search" icon="i-lucide-search" :placeholder="t('Search title or slug')" class="w-64" />
        <USelect v-model="status" :items="statuses" class="w-40" @update:model-value="filter" />
        <UButton type="submit" :label="t('Search')" color="neutral" variant="outline" />
    </form>

    <UTable
        :data="pages.data"
        :columns="columns"
        :empty="t('No pages found.')"
        class="rounded-lg border border-default"
    >
        <template #title-cell="{ row }">
            <span class="font-medium text-highlighted">{{ row.original.title }}</span>
        </template>
        <template #slug-cell="{ row }">
            <span class="text-muted">/pages/{{ row.original.path || row.original.slug }}</span>
        </template>
        <template #status-cell="{ row }">
            <div class="flex flex-wrap gap-1">
                <UBadge
                    v-if="isScheduled(row.original)"
                    color="info"
                    variant="subtle"
                    icon="i-lucide-calendar-clock"
                    :label="t('Scheduled')"
                    :title="new Date(row.original.published_at!).toLocaleString(locale)"
                />
                <UBadge
                    v-else
                    :color="row.original.status === 'published' ? 'success' : 'warning'"
                    variant="subtle"
                    :label="row.original.status === 'published' ? t('Published') : t('Draft')"
                />
                <UBadge
                    v-if="awaitingApproval.includes(row.original.id)"
                    color="info"
                    variant="subtle"
                    icon="i-lucide-clock"
                    :label="t('Awaiting approval')"
                />
            </div>
        </template>
        <template #updated_at-cell="{ row }">
            <LocalTime :value="row.original.updated_at" class="text-muted" />
        </template>
        <template #actions-cell="{ row }">
            <div class="flex justify-end gap-1">
                <UButton
                    v-if="row.original.status === 'published'"
                    icon="i-lucide-eye"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    :aria-label="t('View')"
                    :to="siteUrl(`/pages/${row.original.path || row.original.slug}`)"
                    target="_blank"
                />
                <UButton
                    icon="i-lucide-pencil"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    :aria-label="t('Edit')"
                    :to="`/admin/pages/${row.original.id}/edit`"
                />
                <UButton
                    v-if="may('pages.create')"
                    icon="i-lucide-copy"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    :aria-label="t('Duplicate')"
                    :title="t('Duplicate')"
                    @click="duplicate(row.original.id)"
                />
                <ConfirmDelete
                    :url="`/admin/pages/${row.original.id}`"
                    :title="t('Move “:title” to the trash?', { title: row.original.title })"
                    :description="t('It goes offline right away. You can restore it from the trash for 30 days.')"
                />
            </div>
        </template>
    </UTable>

    <div v-if="pages.last_page > 1" class="mt-4 flex justify-center">
        <UPagination :page="pages.current_page" :total="pages.total" :items-per-page="20" :to="pageUrl" />
    </div>
</template>
