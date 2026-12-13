<script setup lang="ts">
import { usePage } from '@inertiajs/vue3';
import type { TableColumn } from '@nuxt/ui';
import { computed } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import ListPagination from '@/admin/components/ListPagination.vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { Form, Paginated } from '@/shared/types';
import { useSiteUrl } from '@/admin/lib/site';

defineProps<{ forms: Paginated<Form> }>();

const { t } = useI18n();
const siteUrl = useSiteUrl();
const readsMessages = usePage().props.auth.permissions.includes('contact.read');

function submissionsUrl(form: Form): string {
    return `${route('contact.admin.index')}?${new URLSearchParams({ form: form.name })}`;
}

const columns = computed<TableColumn<Form>[]>(() => [
    { accessorKey: 'name', header: t('Name') },
    { accessorKey: 'slug', header: t('Slug') },
    { accessorKey: 'notify', header: t('Notify') },
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
]);
</script>

<template>
    <PageMeta :title="t('Forms')" />
    <PageActions>
        <UButton :label="t('New form')" icon="i-lucide-plus" :to="route('forms.admin.create')" />
    </PageActions>

    <UTable :data="forms.data" :columns="columns" class="rounded-lg border border-default">
        <template #empty>{{ t('No forms yet.') }}</template>
        <template #actions-cell="{ row }">
            <div class="flex justify-end gap-1">
                <UButton
                    v-if="readsMessages"
                    icon="i-lucide-inbox"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    :aria-label="t('Submissions')"
                    :to="submissionsUrl(row.original)"
                />
                <UButton
                    icon="i-lucide-eye"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    :aria-label="t('View')"
                    :to="siteUrl(`/forms/${row.original.slug}`)"
                    target="_blank"
                />
                <UButton
                    icon="i-lucide-pencil"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    :aria-label="t('Edit')"
                    :to="route('forms.admin.edit', { form: row.original.id })"
                />
                <ConfirmDelete
                    :url="route('forms.admin.destroy', { form: row.original.id })"
                    :title="t('Delete this form?')"
                    :description="String(row.original.name ?? '')"
                />
            </div>
        </template>
    </UTable>
    <ListPagination :list="forms" :per-page="20" />
</template>
