<script setup lang="ts">
import type { TableColumn } from '@nuxt/ui';
import { router } from '@inertiajs/vue3';
import { computed } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import ExportButton from '@/admin/components/ExportButton.vue';
import ListPagination from '@/admin/components/ListPagination.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { EventSignUpRow, Paginated } from '@/shared/types';

// Who signed up for which date (modules/events/src/admin.rs). The events themselves are under
// Content → Events.
const props = defineProps<{
    signups: Paginated<EventSignUpRow>;
    events: { id: number; title: string }[];
    filters: { event: number | null; status: string | null };
}>();

const { t, locale } = useI18n();

// In the event's own time zone, as on the site: 19:00 is what the organiser wrote.
function date(row: EventSignUpRow): string {
    const format = new Intl.DateTimeFormat(locale.value, {
        weekday: 'short',
        day: 'numeric',
        month: 'short',
        year: 'numeric',
        hour: 'numeric',
        minute: '2-digit',
        timeZone: row.timeZone,
        timeZoneName: 'short',
    });
    return format.format(new Date(row.starts_at));
}

const ALL = 'all';

const eventItems = computed(() => [
    { label: t('All events'), value: ALL },
    ...props.events.map((event) => ({ label: event.title, value: String(event.id) })),
]);
const statusItems = computed(() => [
    { label: t('Everyone'), value: ALL },
    { label: t('Has a place'), value: 'going' },
    { label: t('Waiting list'), value: 'waiting' },
]);

function filter(changes: { event?: string; status?: string }): void {
    const next = {
        event: changes.event ?? (props.filters.event ? String(props.filters.event) : ALL),
        status: changes.status ?? props.filters.status ?? ALL,
    };
    const query: Record<string, string> = {};
    if (next.event !== ALL) query.event = next.event;
    if (next.status !== ALL) query.status = next.status;
    router.get(route('events.admin.index'), query, { preserveScroll: true });
}

const columns: TableColumn<EventSignUpRow>[] = [
    { accessorKey: 'event', header: t('Event') },
    { accessorKey: 'starts_at', header: t('Date') },
    { accessorKey: 'name', header: t('Name') },
    { accessorKey: 'email', header: t('Email') },
    { accessorKey: 'status', header: t('Status') },
    { id: 'actions', header: '' },
];
</script>

<template>
    <PageMeta :title="t('Event sign-ups')" />
    <ExportButton list="event-sign-ups" />

    <div class="mb-4 flex flex-wrap gap-2">
        <USelect
            :model-value="filters.event ? String(filters.event) : ALL"
            :items="eventItems"
            class="w-64"
            :aria-label="t('Event')"
            @update:model-value="(value: string) => filter({ event: value })"
        />
        <USelect
            :model-value="filters.status ?? ALL"
            :items="statusItems"
            class="w-48"
            :aria-label="t('Status')"
            @update:model-value="(value: string) => filter({ status: value })"
        />
    </div>

    <UTable :data="signups.data" :columns="columns" class="max-w-5xl">
        <template #event-cell="{ row }">{{ row.original.event ?? t('A removed event') }}</template>
        <template #starts_at-cell="{ row }">
            <time :datetime="row.original.starts_at">{{ date(row.original) }}</time>
        </template>
        <template #status-cell="{ row }">
            <UBadge
                :label="row.original.status === 'waiting' ? t('Waiting list') : t('Has a place')"
                :color="row.original.status === 'waiting' ? 'warning' : 'success'"
                variant="subtle"
            />
        </template>
        <template #actions-cell="{ row }">
            <div class="flex justify-end">
                <ConfirmDelete
                    :url="route('events.admin.destroy', { id: row.original.id })"
                    :title="t('Cancel the sign-up of :name?', { name: row.original.name })"
                    :description="
                        t(`If they had a place, the first one waiting gets it and an email. This can’t be undone.`)
                    "
                />
            </div>
        </template>
        <template #empty>
            <p class="py-6 text-center text-sm text-muted">
                {{ t('No sign-ups yet. Turn on “Take sign-ups” on an event to take them.') }}
            </p>
        </template>
    </UTable>
    <ListPagination :list="signups" :per-page="50" class="max-w-5xl" />
</template>
