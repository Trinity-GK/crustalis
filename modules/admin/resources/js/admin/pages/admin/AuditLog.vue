<script setup lang="ts">
import ExportButton from '@/admin/components/ExportButton.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { router } from '@inertiajs/vue3';
import type { TableColumn } from '@nuxt/ui';
import { computed, ref } from 'vue';
import type { AuditEntry, Paginated } from '@/shared/types';
import { useI18n } from '@/shared/i18n';
import LocalTime from '@/shared/components/LocalTime.vue';

const props = defineProps<{
    logs: Paginated<AuditEntry>;
    /** The kinds of event (`page`, `user`…) this site's log holds. */
    kinds: string[];
    filters: { event: string; actor: number | null; actorName: string | null };
}>();

const { t } = useI18n();
// Select options can't have an empty value, so "all events" is `all` here and no filter on the server.
const event = ref(props.filters.event || 'all');
const eventFilter = computed(() => (event.value === 'all' ? '' : event.value));

const columns = computed<TableColumn<AuditEntry>[]>(() => [
    { accessorKey: 'created_at', header: t('When') },
    { accessorKey: 'actorName', header: t('Who') },
    { accessorKey: 'description', header: t('What') },
    { accessorKey: 'ip_address', header: t('IP') },
]);

const names: Record<string, string> = {
    auth: 'Sign-ins and security',
    page: 'Pages',
    entry: 'Entries',
    user: 'Users',
    role: 'Roles',
    media: 'Media',
    media_folder: 'Media folders',
    impersonation: 'Impersonation',
    system: 'System',
    site: 'Sites',
    settings: 'Settings',
    mail_settings: 'Email delivery',
    passkey: 'Passkeys',
    api_token: 'API tokens',
    webhook: 'Webhooks',
    redirect: 'Redirects',
    script: 'Scripts',
    rate_limit: 'Rate limits',
    plugin: 'Plugins',
    import: 'Imports',
    content_type: 'Content model',
    global: 'Globals',
    email: 'Email',
    comment: 'Comments',
};

// Every kind of event in the log, named where the admin knows the name.
const groups = computed(() => [
    { label: t('All events'), value: 'all' },
    ...props.kinds
        .map((kind) => ({ label: names[kind] ? t(names[kind]) : kind.replace(/_/g, ' '), value: `${kind}.` }))
        .sort((a, b) => a.label.localeCompare(b.label)),
]);

function query(page?: number): Record<string, string> {
    return {
        ...(eventFilter.value ? { event: eventFilter.value } : {}),
        ...(props.filters.actor ? { actor: String(props.filters.actor) } : {}),
        ...(page ? { page: String(page) } : {}),
    };
}

function pageUrl(page: number): string {
    return `/admin/audit?${new URLSearchParams(query(page))}`;
}

function filter(): void {
    router.get('/admin/audit', query(), { preserveState: true, preserveScroll: true });
}

function showEveryone(): void {
    router.get('/admin/audit', eventFilter.value ? { event: eventFilter.value } : {}, { preserveScroll: true });
}

function details(entry: AuditEntry): string | null {
    if (entry.properties === null || entry.properties === undefined) return null;
    return JSON.stringify(entry.properties, null, 2);
}
</script>

<template>
    <PageMeta :title="t('Audit log')" />
    <ExportButton list="audit-log" />
    <div class="mb-4 flex items-center gap-2">
        <USelect v-model="event" :items="groups" class="w-64" @update:model-value="filter" />
        <UBadge v-if="filters.actor" color="neutral" variant="subtle" size="lg">
            {{ t('By :name', { name: filters.actorName ?? `#${filters.actor}` }) }}
            <UButton
                icon="i-lucide-x"
                color="neutral"
                variant="link"
                size="xs"
                :aria-label="t('Show everyone')"
                @click="showEveryone"
            />
        </UBadge>
        <span class="text-sm text-muted">{{ t(':count entries · kept for one year', { count: logs.total }) }}</span>
    </div>

    <UTable
        :data="logs.data"
        :columns="columns"
        :empty="t('No matching entries.')"
        class="rounded-lg border border-default"
    >
        <template #created_at-cell="{ row }">
            <LocalTime :value="row.original.created_at" class="whitespace-nowrap text-muted" />
        </template>
        <template #actorName-cell="{ row }">
            <span>{{ row.original.actorName ?? t('Anonymous') }}</span>
        </template>
        <template #description-cell="{ row }">
            <div>
                <p class="text-highlighted">{{ row.original.description }}</p>
                <p class="font-mono text-xs text-muted">{{ row.original.event }}</p>
                <details v-if="details(row.original)" class="mt-1 text-xs">
                    <summary class="cursor-pointer text-muted">{{ t('Details') }}</summary>
                    <pre class="mt-1 max-w-xl overflow-x-auto rounded bg-elevated p-2 whitespace-pre-wrap">{{
                        details(row.original)
                    }}</pre>
                </details>
            </div>
        </template>
        <template #ip_address-cell="{ row }">
            <span class="font-mono text-xs text-muted" :title="row.original.user_agent ?? ''">{{
                row.original.ip_address ?? '—'
            }}</span>
        </template>
    </UTable>

    <div v-if="logs.last_page > 1" class="mt-4 flex justify-center">
        <UPagination :page="logs.current_page" :total="logs.total" :items-per-page="50" :to="pageUrl" />
    </div>
</template>
