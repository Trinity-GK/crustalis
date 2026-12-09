<script setup lang="ts">
import { router, useForm, usePage } from '@inertiajs/vue3';
import type { TableColumn } from '@nuxt/ui';
import { computed, ref } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { NewsletterSubscriber, Paginated } from '@/shared/types';

const props = defineProps<{
    subscribers: Paginated<NewsletterSubscriber>;
    counts: Record<'pending' | 'confirmed' | 'unsubscribed', number>;
    filters: { search: string; status: string };
}>();

const { t, locale } = useI18n();
const page = usePage();
const canTransfer = computed(() => page.props.auth.permissions.includes('newsletter.export'));

// Select options can't have an empty value, so "everyone" is `all` here and no filter on the server.
const status = ref(props.filters.status || 'all');
const search = ref(props.filters.search);
const statuses = computed(() => [
    { label: t('Everyone'), value: 'all' },
    { label: `${t('Confirmed')} (${props.counts.confirmed})`, value: 'confirmed' },
    { label: `${t('Waiting for confirmation')} (${props.counts.pending})`, value: 'pending' },
    { label: `${t('Unsubscribed')} (${props.counts.unsubscribed})`, value: 'unsubscribed' },
]);

function query(): Record<string, string> {
    const filters: Record<string, string> = {};
    if (search.value) filters.search = search.value;
    if (status.value !== 'all') filters.status = status.value;
    return filters;
}

function pageUrl(page: number): string {
    const params = new URLSearchParams({ ...query(), page: String(page) });
    return `${route('newsletter.admin.subscribers.index')}?${params}`;
}

function filter(): void {
    router.get(route('newsletter.admin.subscribers.index'), query(), { preserveState: true, preserveScroll: true });
}

const upload = useForm<{ file: File | null }>({ file: null });

function importFile(event: Event): void {
    upload.file = (event.target as HTMLInputElement).files?.[0] ?? null;
    upload.post(route('newsletter.admin.transfers.import'), { preserveScroll: true, onFinish: () => upload.reset() });
}

const columns = computed<TableColumn<NewsletterSubscriber>[]>(() => [
    { accessorKey: 'email', header: t('Email') },
    { accessorKey: 'locale', header: t('Language') },
    { accessorKey: 'status', header: t('Status') },
    { accessorKey: 'consented_at', header: t('Consent') },
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
]);

const statusLabel = (value: string): string =>
    ({ pending: t('Waiting for confirmation'), confirmed: t('Confirmed'), unsubscribed: t('Unsubscribed') })[value] ??
    value;
</script>

<template>
    <PageMeta :title="t('Newsletter')" />
    <PageActions>
        <UButton
            :label="t('Campaigns')"
            icon="i-lucide-send"
            color="neutral"
            variant="outline"
            :to="route('newsletter.admin.campaigns.index')"
        />
        <template v-if="canTransfer">
            <UButton
                :label="t('Export CSV')"
                icon="i-lucide-download"
                color="neutral"
                variant="outline"
                :href="route('newsletter.admin.transfers.export')"
                external
            />
            <label>
                <span class="sr-only">{{ t('Import CSV') }}</span>
                <input type="file" accept=".csv,text/csv" class="hidden" @change="importFile" />
                <UButton
                    as="span"
                    :label="t('Import CSV')"
                    icon="i-lucide-upload"
                    color="neutral"
                    variant="outline"
                    :loading="upload.processing"
                    class="cursor-pointer"
                />
            </label>
        </template>
    </PageActions>

    <p v-if="upload.errors.file" class="mb-4 text-sm text-error">{{ upload.errors.file }}</p>

    <div class="mb-4 flex flex-wrap items-center gap-2">
        <UInput
            v-model="search"
            icon="i-lucide-search"
            :placeholder="t('Search by email')"
            class="w-64"
            @keyup.enter="filter"
        />
        <USelect v-model="status" :items="statuses" class="w-64" @update:model-value="filter" />
    </div>

    <UTable :data="subscribers.data" :columns="columns" class="rounded-lg border border-default">
        <template #empty>{{ t('No subscribers yet.') }}</template>
        <template #status-cell="{ row }">{{ statusLabel(row.original.status) }}</template>
        <template #consented_at-cell="{ row }">
            <span class="whitespace-nowrap text-muted">
                {{ new Date(row.original.consented_at).toLocaleString(locale) }} · {{ row.original.source }}
            </span>
        </template>
        <template #actions-cell="{ row }">
            <ConfirmDelete
                :url="route('newsletter.admin.subscribers.destroy', { subscriber: row.original.id })"
                :title="t('Delete this subscriber?')"
                :description="
                    t(
                        'Their address and consent record are erased. To stop emails but keep the record, they can unsubscribe.',
                    )
                "
            />
        </template>
    </UTable>

    <div v-if="subscribers.last_page > 1" class="mt-4 flex justify-center">
        <UPagination :page="subscribers.current_page" :total="subscribers.total" :items-per-page="50" :to="pageUrl" />
    </div>
</template>
