<script setup lang="ts">
// "Export" on a list the exports module offers (`Module::exports`): what the list shows now, with
// its filters, as an Excel or CSV file. Shown only while the module is on and the person may
// export that list; the server checks again.
import { usePage } from '@inertiajs/vue3';
import { computed } from 'vue';
import PageActions from '@/admin/components/PageActions.vue';
import { useI18n } from '@/shared/i18n';

const props = defineProps<{ list: string }>();

const page = usePage();
const { t } = useI18n();

const offered = computed(() =>
    ((page.props.modules.exports as { lists?: string[] } | undefined)?.lists ?? []).includes(props.list),
);

// A plain navigation, not an Inertia visit, so the browser saves the file.
function download(format: 'csv' | 'xlsx'): void {
    const query = new URLSearchParams(page.url.split('?')[1] ?? '');
    query.delete('page');
    query.set('format', format);
    window.location.href = `/admin/exports/${encodeURIComponent(props.list)}?${query.toString()}`;
}

const items = computed(() => [
    { label: t('Excel (.xlsx)'), icon: 'i-lucide-file-spreadsheet', onSelect: () => download('xlsx') },
    { label: t('CSV'), icon: 'i-lucide-file-text', onSelect: () => download('csv') },
]);
</script>

<template>
    <PageActions v-if="offered">
        <UDropdownMenu :items="items">
            <UButton :label="t('Export')" icon="i-lucide-download" color="neutral" variant="outline" />
        </UDropdownMenu>
    </PageActions>
</template>
