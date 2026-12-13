<script setup lang="ts">
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { router } from '@inertiajs/vue3';
import type { TableColumn } from '@nuxt/ui';
import { computed, ref } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import { useSiteUrl } from '@/admin/lib/site';
import type { CmsPage, ContentType, Paginated, PageStatus } from '@/shared/types';
import { useI18n } from '@/shared/i18n';
import LocalTime from '@/shared/components/LocalTime.vue';

const props = defineProps<{
    contentType: ContentType;
    entries: Paginated<CmsPage>;
    filters: { search: string; status: PageStatus | null };
    canCreate: boolean;
    canDelete: boolean;
}>();

const { t } = useI18n();
const siteUrl = useSiteUrl();
const base = `/admin/content/${props.contentType.key}`;

const search = ref(props.filters.search);
const status = ref<string>(props.filters.status ?? 'all');

const statuses = computed(() => [
    { label: t('All statuses'), value: 'all' },
    { label: t('Draft'), value: 'draft' },
    { label: t('Published'), value: 'published' },
]);

function isScheduled(entry: CmsPage): boolean {
    return entry.status === 'published' && entry.published_at !== null && new Date(entry.published_at) > new Date();
}

function filter(): void {
    router.get(
        base,
        { search: search.value || undefined, status: status.value === 'all' ? undefined : status.value },
        { preserveState: true, preserveScroll: true, replace: true },
    );
}

function pageUrl(page: number): string {
    const query = new URLSearchParams({ page: String(page) });
    if (search.value) query.set('search', search.value);
    if (status.value !== 'all') query.set('status', status.value);
    return `${base}?${query}`;
}

const columns = computed<TableColumn<CmsPage>[]>(() => [
    { accessorKey: 'title', header: t('Title') },
    { accessorKey: 'status', header: t('Status') },
    { accessorKey: 'published_at', header: t('Date') },
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
]);
</script>

<template>
    <PageMeta :title="t(contentType.plural)" />
    <PageActions>
        <UButton
            v-if="$page.props.auth.permissions.includes('pages.view')"
            :label="t('Trash')"
            icon="i-lucide-trash"
            color="neutral"
            variant="outline"
            to="/admin/pages/trash"
        />
        <UButton
            v-if="canCreate"
            :label="t('New :type', { type: t(contentType.singular) })"
            icon="i-lucide-plus"
            :to="`${base}/create`"
        />
    </PageActions>

    <form class="mb-4 flex flex-wrap items-center gap-2" @submit.prevent="filter">
        <UInput v-model="search" icon="i-lucide-search" :placeholder="t('Search title or slug')" class="w-64" />
        <USelect v-model="status" :items="statuses" class="w-40" @update:model-value="filter" />
        <UButton type="submit" :label="t('Search')" color="neutral" variant="outline" />
    </form>

    <UTable
        :data="entries.data"
        :columns="columns"
        :empty="t('Nothing here yet.')"
        class="rounded-lg border border-default"
    >
        <template #title-cell="{ row }">
            <span class="font-medium text-highlighted">{{ row.original.title }}</span>
            <span class="block text-xs text-muted">/{{ contentType.prefix }}/{{ row.original.slug }}</span>
        </template>
        <template #status-cell="{ row }">
            <UBadge
                v-if="isScheduled(row.original)"
                color="info"
                variant="subtle"
                icon="i-lucide-calendar-clock"
                :label="t('Scheduled')"
            />
            <UBadge
                v-else
                :color="row.original.status === 'published' ? 'success' : 'warning'"
                variant="subtle"
                :label="row.original.status === 'published' ? t('Published') : t('Draft')"
            />
        </template>
        <template #published_at-cell="{ row }">
            <LocalTime v-if="row.original.published_at" :value="row.original.published_at" class="text-muted" />
            <span v-else class="text-muted">—</span>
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
                    :to="siteUrl(`/${contentType.prefix}/${row.original.slug}`)"
                    target="_blank"
                />
                <UButton
                    icon="i-lucide-pencil"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    :aria-label="t('Edit')"
                    :to="`${base}/${row.original.id}/edit`"
                />
                <ConfirmDelete
                    v-if="canDelete"
                    :url="`${base}/${row.original.id}`"
                    :title="t('Move “:title” to the trash?', { title: row.original.title })"
                    :description="t('It goes offline right away. You can restore it from the trash for 30 days.')"
                />
            </div>
        </template>
    </UTable>

    <div v-if="entries.last_page > 1" class="mt-4 flex justify-center">
        <UPagination :page="entries.current_page" :total="entries.total" :items-per-page="20" :to="pageUrl" />
    </div>
</template>
