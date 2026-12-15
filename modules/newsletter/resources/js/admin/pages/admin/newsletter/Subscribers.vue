<script setup lang="ts">
import { router, useForm, usePage } from '@inertiajs/vue3';
import type { TableColumn } from '@nuxt/ui';
import { computed, ref } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { NewsletterSubscriber, NewsletterTag, Paginated } from '@/shared/types';
import LocalTime from '@/shared/components/LocalTime.vue';

const props = defineProps<{
    subscribers: Paginated<NewsletterSubscriber>;
    counts: Record<'pending' | 'confirmed' | 'unsubscribed', number>;
    tags: NewsletterTag[];
    tagsOf: Record<string, string[]>;
    filters: { search: string; status: string; tag: number | null };
}>();

const { t, locale } = useI18n();
const page = usePage();
const canTransfer = computed(() => page.props.auth.permissions.includes('newsletter.export'));

// Select options can't have an empty value, so "everyone" is `all` here and no filter on the server.
const status = ref(props.filters.status || 'all');
const search = ref(props.filters.search);
const tag = ref(props.filters.tag ? String(props.filters.tag) : 'all');
const tagFilters = computed(() => [
    { label: t('Any tag'), value: 'all' },
    ...props.tags.map((tag) => ({ label: tag.name, value: String(tag.id) })),
]);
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
    if (tag.value !== 'all') filters.tag = tag.value;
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
const fileInput = ref<HTMLInputElement | null>(null);

function importFile(event: Event): void {
    const input = event.target as HTMLInputElement;
    upload.file = input.files?.[0] ?? null;
    upload.post(route('newsletter.admin.transfers.import'), {
        preserveScroll: true,
        onFinish: () => {
            upload.reset();
            input.value = '';
        },
    });
}

const filtered = computed(() => Boolean(props.filters.search || props.filters.status || props.filters.tag));
const statusColor = (value: string) =>
    ({ confirmed: 'success', pending: 'warning' } as const)[value as 'confirmed'] ?? 'neutral';

// Tags are set per subscriber; a tag nobody has anymore is deleted.
const editing = ref<number | null>(null);
const editedTags = ref<string[]>([]);

function editTags(subscriber: NewsletterSubscriber): void {
    editing.value = subscriber.id;
    editedTags.value = [...(props.tagsOf[subscriber.id] ?? [])];
}

function saveTags(): void {
    if (editing.value === null) return;
    router.put(
        route('newsletter.admin.subscriber_tags.update', { subscriber: editing.value }),
        { tags: editedTags.value },
        { preserveScroll: true, onSuccess: () => (editing.value = null) },
    );
}

const columns = computed<TableColumn<NewsletterSubscriber>[]>(() => [
    { accessorKey: 'email', header: t('Email') },
    { accessorKey: 'locale', header: t('Language') },
    { accessorKey: 'status', header: t('Status') },
    { id: 'tags', header: t('Tags') },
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
            <input ref="fileInput" type="file" accept=".csv,text/csv" class="hidden" @change="importFile" />
            <UPopover mode="hover" :content="{ side: 'bottom', align: 'end' }">
                <UButton
                    :label="t('Import CSV')"
                    icon="i-lucide-upload"
                    color="neutral"
                    variant="outline"
                    :loading="upload.processing"
                    @click="fileInput?.click()"
                />
                <template #content>
                    <p class="max-w-xs p-3 text-sm">
                        {{
                            t(
                                'The first row names the columns: email is required; locale, status (confirmed only where you have their consent) and tags (separated by |) are optional. An export has the same layout.',
                            )
                        }}
                    </p>
                </template>
            </UPopover>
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
        <USelect v-if="tags.length" v-model="tag" :items="tagFilters" class="w-48" @update:model-value="filter" />
        <span class="ms-auto text-sm text-muted tabular-nums">
            {{ t(':count subscribers', { count: subscribers.total }) }}
        </span>
    </div>

    <UTable :data="subscribers.data" :columns="columns" class="rounded-lg border border-default">
        <template #empty>
            <p class="py-6 text-center text-sm text-muted">
                {{
                    filtered
                        ? t('Nobody matches these filters.')
                        : t('No subscribers yet. People sign up on /newsletter or with a sign-up block on a page.')
                }}
            </p>
        </template>
        <template #status-cell="{ row }">
            <UBadge
                :label="statusLabel(row.original.status)"
                :color="statusColor(row.original.status)"
                variant="subtle"
                :title="
                    row.original.status === 'unsubscribed'
                        ? t('Only they can subscribe again, by signing up themselves.')
                        : undefined
                "
            />
        </template>
        <template #tags-cell="{ row }">
            <div class="flex flex-wrap items-center gap-1">
                <UBadge v-for="name in tagsOf[row.original.id] ?? []" :key="name" color="neutral" variant="subtle">
                    {{ name }}
                </UBadge>
                <UButton
                    icon="i-lucide-tag"
                    size="xs"
                    color="neutral"
                    variant="ghost"
                    :aria-label="t('Edit tags')"
                    @click="editTags(row.original)"
                />
            </div>
        </template>
        <template #consented_at-cell="{ row }">
            <span class="whitespace-nowrap text-muted">
                <LocalTime :value="row.original.consented_at" /> · {{ row.original.source }}
                <template v-if="row.original.opt_in === 'single'"> · {{ t('Single opt-in') }}</template>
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

    <UModal :open="editing !== null" :title="t('Tags')" @update:open="(open) => !open && (editing = null)">
        <template #body>
            <UFormField :help="t('Press Enter after each tag. Campaigns can go to subscribers with a tag.')">
                <UInputTags v-model="editedTags" :max-length="60" class="w-full" />
            </UFormField>
        </template>
        <template #footer>
            <div class="flex w-full justify-end gap-2">
                <UButton :label="t('Cancel')" color="neutral" variant="ghost" @click="editing = null" />
                <UButton :label="t('Save')" @click="saveTags" />
            </div>
        </template>
    </UModal>

    <div v-if="subscribers.last_page > 1" class="mt-4 flex justify-center">
        <UPagination :page="subscribers.current_page" :total="subscribers.total" :items-per-page="50" :to="pageUrl" />
    </div>
</template>
