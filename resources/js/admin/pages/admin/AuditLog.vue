<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import type { TableColumn } from '@nuxt/ui';
import { computed, ref } from 'vue';
import AdminLayout from '@/admin/layouts/AdminLayout.vue';
import type { AuditEntry, Paginated } from '@/shared/types';
import { useI18n } from '@/shared/i18n';

const props = defineProps<{ logs: Paginated<AuditEntry>; filters: { event: string; actor: number | null } }>();

const { t, locale } = useI18n();
// Select options can't have an empty value, so "all events" is `all` here and no filter on the server.
const event = ref(props.filters.event || 'all');
const eventFilter = computed(() => (event.value === 'all' ? '' : event.value));

const columns = computed<TableColumn<AuditEntry>[]>(() => [
    { accessorKey: 'created_at', header: t('When') },
    { accessorKey: 'actorName', header: t('Who') },
    { accessorKey: 'description', header: t('What') },
    { accessorKey: 'ip_address', header: t('IP') },
]);

const groups = computed(() => [
    { label: t('All events'), value: 'all' },
    { label: t('Sign-ins and security'), value: 'auth.' },
    { label: t('Pages'), value: 'page.' },
    { label: t('Users'), value: 'user.' },
    { label: t('Roles'), value: 'role.' },
    { label: t('Media'), value: 'media.' },
    { label: t('Impersonation'), value: 'impersonation.' },
    { label: t('System'), value: 'system.' },
]);

function filter(): void {
    router.get(
        '/admin/audit',
        { event: eventFilter.value || undefined },
        { preserveState: true, preserveScroll: true },
    );
}
</script>

<template>
    <AdminLayout :title="t('Audit log')">
        <div class="mb-4 flex items-center gap-2">
            <USelect v-model="event" :items="groups" class="w-64" @update:model-value="filter" />
            <span class="text-sm text-muted">{{ t(':count entries · kept for one year', { count: logs.total }) }}</span>
        </div>

        <UTable
            :data="logs.data"
            :columns="columns"
            :empty="t('No matching entries.')"
            class="rounded-lg border border-default"
        >
            <template #created_at-cell="{ row }">
                <span class="whitespace-nowrap text-muted">{{
                    new Date(row.original.created_at).toLocaleString(locale)
                }}</span>
            </template>
            <template #actorName-cell="{ row }">
                <span>{{ row.original.actorName ?? t('Anonymous') }}</span>
            </template>
            <template #description-cell="{ row }">
                <div>
                    <p class="text-highlighted">{{ row.original.description }}</p>
                    <p class="font-mono text-xs text-muted">{{ row.original.event }}</p>
                </div>
            </template>
            <template #ip_address-cell="{ row }">
                <span class="font-mono text-xs text-muted" :title="row.original.user_agent ?? ''">{{
                    row.original.ip_address ?? '—'
                }}</span>
            </template>
        </UTable>

        <div v-if="logs.last_page > 1" class="mt-4 flex justify-center">
            <UPagination
                :page="logs.current_page"
                :total="logs.total"
                :items-per-page="50"
                :to="
                    (page: number) =>
                        `/admin/audit?page=${page}${eventFilter ? `&event=${encodeURIComponent(eventFilter)}` : ''}`
                "
            />
        </div>
    </AdminLayout>
</template>
