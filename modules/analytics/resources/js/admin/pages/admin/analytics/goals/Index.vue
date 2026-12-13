<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import type { TableColumn } from '@nuxt/ui';
import { computed } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { AnalyticsGoalResult } from '@/shared/types';

const props = defineProps<{ goals: AnalyticsGoalResult[]; visitors: number }>();

const { t, locale } = useI18n();

const form = useForm('post', route('analytics.admin.goals.store'), { name: '', kind: 'page', target: '' });

const kinds = computed(() => [
    { label: t('A page is reached'), value: 'page' },
    { label: t('A link or button is clicked'), value: 'click' },
    { label: t('A form is sent'), value: 'form' },
]);

const targetLabel = computed(
    () => ({ page: t('Page'), click: t('Link or name'), form: t('Form') })[form.kind] ?? t('Page'),
);

const targetHelp = computed(
    () =>
        ({
            page: t('A path on this site, such as /contact/thanks.'),
            click: t(
                'A link’s address, such as /pricing or https://shop.example.com, or a name you give a button or link with data-goal="name".',
            ),
            form: t('The form’s slug, as in its address: contact for /forms/contact.'),
        })[form.kind] ?? '',
);

const columns = computed<TableColumn<AnalyticsGoalResult>[]>(() => [
    { accessorKey: 'name', header: t('Goal') },
    { accessorKey: 'conversions', header: t('Reached, 30 days'), meta: { class: { td: 'tabular-nums' } } },
    { accessorKey: 'visitors', header: t('Visitors'), meta: { class: { td: 'tabular-nums' } } },
    { id: 'rate', header: t('Of all visitors') },
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
]);

function describe(goal: AnalyticsGoalResult): string {
    if (goal.kind === 'page') {
        return t('Reaching :target', { target: goal.target });
    }
    if (goal.kind === 'form') {
        return t('Sending the :target form', { target: goal.target });
    }
    return t('Clicking :target', { target: goal.target });
}

function rate(goal: AnalyticsGoalResult): string {
    if (props.visitors === 0) {
        return '–';
    }
    return (goal.visitors / props.visitors).toLocaleString(locale.value, {
        style: 'percent',
        maximumFractionDigits: 1,
    });
}

function add(): void {
    form.submit({ preserveScroll: true, onSuccess: () => form.reset() });
}
</script>

<template>
    <PageMeta :title="t('Goals')" />

    <p class="mb-4 max-w-2xl text-sm text-muted">
        {{
            t(
                'A goal is something you hope visitors do. Each is counted like page views: once a day per visitor, without cookies, leaving out bots and staff. Experiments can use the same goals.',
            )
        }}
    </p>

    <UTable :data="goals" :columns="columns" class="rounded-lg border border-default">
        <template #name-cell="{ row }">
            <p class="font-medium text-highlighted">{{ row.original.name }}</p>
            <p class="font-mono text-xs text-muted">{{ describe(row.original) }}</p>
        </template>
        <template #conversions-cell="{ row }">{{ row.original.conversions.toLocaleString(locale) }}</template>
        <template #visitors-cell="{ row }">{{ row.original.visitors.toLocaleString(locale) }}</template>
        <template #rate-cell="{ row }">{{ rate(row.original) }}</template>
        <template #actions-cell="{ row }">
            <ConfirmDelete
                :url="route('analytics.admin.goals.destroy', { goal: row.original.id })"
                :title="t('Remove the goal “:name”?', { name: row.original.name })"
                :description="t(`What it counted goes with it. This can’t be undone.`)"
            />
        </template>
        <template #empty>
            <p class="py-6 text-center text-sm text-muted">{{ t('No goals yet.') }}</p>
        </template>
    </UTable>

    <h2 class="mt-8 mb-3 font-semibold text-highlighted">{{ t('Add a goal') }}</h2>
    <form class="max-w-2xl space-y-5" @submit.prevent="add">
        <UFormField :label="t('Name')" name="name" required :error="form.errors.name">
            <UInput v-model="form.name" class="w-full" maxlength="100" :placeholder="t('Booked a table')" />
        </UFormField>

        <UFormField :label="t('Counts when')" name="kind" required :error="form.errors.kind">
            <USelect v-model="form.kind" :items="kinds" class="w-full" />
        </UFormField>

        <UFormField :label="targetLabel" name="target" required :help="targetHelp" :error="form.errors.target">
            <UInput v-model="form.target" class="w-full font-mono" maxlength="255" />
        </UFormField>

        <UButton type="submit" :label="t('Add goal')" icon="i-lucide-plus" :loading="form.processing" />
    </form>
</template>
