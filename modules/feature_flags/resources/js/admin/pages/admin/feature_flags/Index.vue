<script setup lang="ts">
import type { TableColumn } from '@nuxt/ui';
import { computed } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { Experiment, FeatureFlag } from '@/shared/types';

defineProps<{ flags: FeatureFlag[]; experiments: Experiment[] }>();

const { t } = useI18n();

const flagColumns = computed<TableColumn<FeatureFlag>[]>(() => [
    { accessorKey: 'key', header: t('Flag') },
    { accessorKey: 'state', header: t('On for') },
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
]);

const experimentColumns = computed<TableColumn<Experiment>[]>(() => [
    { accessorKey: 'name', header: t('Experiment') },
    { accessorKey: 'goal', header: t('Goal') },
    { id: 'status', header: t('Status') },
]);

function audience(flag: FeatureFlag): string {
    if (flag.state === 'on') {
        return t('Everyone');
    }
    if (flag.state === 'off') {
        return t('Nobody');
    }
    const parts = [];
    if (flag.roles) {
        parts.push(t('Roles: :roles', { roles: flag.roles.split(',').join(', ') }));
    }
    if (flag.percent > 0) {
        parts.push(t(':percent% of visitors', { percent: flag.percent }));
    }
    return parts.join(' · ') || t('Nobody');
}
</script>

<template>
    <PageMeta :title="t('Flags')" />
    <PageActions>
        <UButton
            :label="t('New experiment')"
            icon="i-lucide-split"
            color="neutral"
            variant="outline"
            :to="route('feature_flags.admin.experiments.create')"
        />
        <UButton :label="t('New flag')" icon="i-lucide-plus" :to="route('feature_flags.admin.flags.create')" />
    </PageActions>

    <p class="mb-4 max-w-2xl text-sm text-muted">
        {{
            t(
                'Switch features on for everyone, some roles or a share of visitors, and test versions of a block against a goal. A flag block shows its content only while its flag is on.',
            )
        }}
    </p>

    <UTable :data="flags" :columns="flagColumns" class="rounded-lg border border-default">
        <template #key-cell="{ row }">
            <p class="font-mono font-medium text-highlighted">{{ row.original.key }}</p>
            <p v-if="row.original.description" class="text-xs text-muted">{{ row.original.description }}</p>
        </template>
        <template #state-cell="{ row }">
            <UBadge
                :label="audience(row.original)"
                :color="row.original.state === 'off' ? 'neutral' : 'primary'"
                variant="subtle"
                size="sm"
            />
        </template>
        <template #actions-cell="{ row }">
            <div class="flex justify-end gap-1">
                <UButton
                    icon="i-lucide-pencil"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    :aria-label="t('Edit')"
                    :to="route('feature_flags.admin.flags.edit', { feature_flag: row.original.id })"
                />
                <ConfirmDelete
                    :url="route('feature_flags.admin.flags.destroy', { feature_flag: row.original.id })"
                    :title="t('Remove the :key flag?', { key: row.original.key })"
                    :description="t(`Code and blocks that ask for it get off. This can’t be undone.`)"
                />
            </div>
        </template>
        <template #empty>
            <p class="py-6 text-center text-sm text-muted">{{ t('No flags yet.') }}</p>
        </template>
    </UTable>

    <h2 class="mt-8 mb-3 font-semibold text-highlighted">{{ t('Experiments') }}</h2>
    <UTable :data="experiments" :columns="experimentColumns" class="rounded-lg border border-default">
        <template #name-cell="{ row }">
            <ULink
                :to="route('feature_flags.admin.experiments.show', { experiment: row.original.id })"
                class="font-medium text-highlighted"
            >
                {{ row.original.name }}
            </ULink>
            <p class="font-mono text-xs text-muted">{{ row.original.key }}</p>
        </template>
        <template #goal-cell="{ row }">
            <span class="font-mono text-sm">{{ row.original.goal }}</span>
        </template>
        <template #status-cell="{ row }">
            <UBadge
                :label="
                    row.original.winner === null
                        ? t('Running')
                        : t('Kept version :version', { version: String.fromCharCode(65 + row.original.winner) })
                "
                :color="row.original.winner === null ? 'primary' : 'neutral'"
                variant="subtle"
                size="sm"
            />
        </template>
        <template #empty>
            <p class="py-6 text-center text-sm text-muted">{{ t('No experiments yet.') }}</p>
        </template>
    </UTable>
</template>
