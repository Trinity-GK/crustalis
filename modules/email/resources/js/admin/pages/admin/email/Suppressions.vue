<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import type { TableColumn } from '@nuxt/ui';
import { computed, ref } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { EmailSuppression, Paginated } from '@/shared/types';
import LocalTime from '@/shared/components/LocalTime.vue';

// Server side: modules/email/src/admin/suppressions.rs. Addresses are kept as hashes, so a search
// types the whole address, which the server hashes.
const props = defineProps<{
    suppressions: Paginated<EmailSuppression>;
    filters: { search: string; reason: string };
}>();

const { t } = useI18n();

const search = ref(props.filters.search);
const reason = ref(props.filters.reason || 'all');
const reasonLabels = computed<Record<string, string>>(() => ({
    unsubscribed: t('Unsubscribed'),
    bounced: t('Bounced'),
    complained: t('Marked as spam'),
    manual: t('Added by staff'),
}));
const reasons = computed(() => [
    { label: t('Any reason'), value: 'all' },
    ...Object.entries(reasonLabels.value).map(([value, label]) => ({ label, value })),
]);

function query(): Record<string, string> {
    const filters: Record<string, string> = {};
    if (search.value) filters.search = search.value;
    if (reason.value !== 'all') filters.reason = reason.value;
    return filters;
}

function filter(): void {
    router.get(route('email.admin.suppressions.index'), query(), { preserveState: true, preserveScroll: true });
}

function pageUrl(page: number): string {
    return `${route('email.admin.suppressions.index')}?${new URLSearchParams({ ...query(), page: String(page) })}`;
}

const form = useForm({ address: '', scope: 'all' });
const scopes = computed(() => [
    { label: t('All email'), value: 'all' },
    { label: t('Marketing email'), value: 'marketing' },
]);

function add(): void {
    form.post(route('email.admin.suppressions.store'), { preserveScroll: true, onSuccess: () => form.reset() });
}

const scopeLabel = (scope: string): string =>
    scope === 'all'
        ? t('All email')
        : scope === 'marketing'
          ? t('Marketing email')
          : t('Marketing email from :source', { source: scope.replace(/^source:/, '') });

const columns = computed<TableColumn<EmailSuppression>[]>(() => [
    { accessorKey: 'addressHash', header: t('Address (hashed)') },
    { accessorKey: 'scope', header: t('Stops') },
    { accessorKey: 'reason', header: t('Reason') },
    { accessorKey: 'createdAt', header: t('Since') },
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
]);
</script>

<template>
    <PageMeta :title="t('Suppressions')" />

    <p class="mb-4 max-w-3xl text-sm text-muted">
        {{
            t(
                'Addresses the site doesn’t email, kept as a hash. Unsubscribes, bounces and spam complaints add them; every email checks the list.',
            )
        }}
    </p>

    <UCard class="mb-6 max-w-3xl">
        <form class="flex flex-wrap items-start gap-2" @submit.prevent="add">
            <UFormField :error="form.errors.address" class="w-72">
                <UInput v-model="form.address" type="email" :placeholder="t('Address to suppress')" class="w-full" />
            </UFormField>
            <USelect v-model="form.scope" :items="scopes" class="w-48" />
            <UButton type="submit" :label="t('Add')" icon="i-lucide-plus" :loading="form.processing" />
        </form>
    </UCard>

    <div class="mb-4 flex flex-wrap items-center gap-2">
        <form class="flex items-center gap-2" @submit.prevent="filter">
            <UInput
                v-model="search"
                type="email"
                icon="i-lucide-search"
                :placeholder="t('Find an address')"
                class="w-72"
            />
            <UButton type="submit" :label="t('Find')" color="neutral" variant="outline" />
        </form>
        <USelect v-model="reason" :items="reasons" class="w-48" @update:model-value="filter" />
        <UButton
            v-if="filters.search || filters.reason"
            :label="t('Show all')"
            icon="i-lucide-x"
            color="neutral"
            variant="ghost"
            @click="
                search = '';
                reason = 'all';
                filter();
            "
        />
    </div>
    <p class="-mt-2 mb-4 text-xs text-muted">
        {{ t('Type the whole address: the list keeps only a hash of each, so parts of one can’t be matched.') }}
    </p>

    <UTable :data="suppressions.data" :columns="columns" class="rounded-lg border border-default">
        <template #empty>{{ filters.search ? t('That address isn’t on the list.') : t('No addresses yet.') }}</template>
        <template #addressHash-cell="{ row }">
            <code class="text-xs" :title="row.original.addressHash">{{ row.original.addressHash.slice(0, 16) }}…</code>
        </template>
        <template #scope-cell="{ row }">{{ scopeLabel(row.original.scope) }}</template>
        <template #reason-cell="{ row }">{{ reasonLabels[row.original.reason] ?? row.original.reason }}</template>
        <template #createdAt-cell="{ row }">
            <LocalTime
                :value="row.original.createdAt"
                :options="{ dateStyle: 'medium' }"
                class="whitespace-nowrap text-muted"
            />
        </template>
        <template #actions-cell="{ row }">
            <ConfirmDelete
                :url="route('email.admin.suppressions.destroy', { suppression: row.original.id })"
                :title="t('Take this address off the list?')"
                :description="
                    t('The site may email it again. Someone who unsubscribed should only be taken off if they ask.')
                "
            />
        </template>
    </UTable>

    <div v-if="suppressions.last_page > 1" class="mt-4 flex justify-center">
        <UPagination :page="suppressions.current_page" :total="suppressions.total" :items-per-page="50" :to="pageUrl" />
    </div>
</template>
