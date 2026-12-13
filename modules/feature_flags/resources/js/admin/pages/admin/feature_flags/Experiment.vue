<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { computed } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { Experiment, ExperimentPage, ExperimentVersionResult } from '@/shared/types';

const props = defineProps<{ experiment: Experiment; results: ExperimentVersionResult[]; pages: ExperimentPage[] }>();

const { t, locale } = useI18n();

const running = computed(() => props.experiment.winner === null);

function letter(version: number): string {
    return String.fromCharCode(65 + version);
}

function n(value: number): string {
    return new Intl.NumberFormat(locale.value).format(value);
}

function percent(value: number): string {
    return new Intl.NumberFormat(locale.value, { style: 'percent', maximumFractionDigits: 1 }).format(value);
}

function keep(version: number): void {
    router.post(route('feature_flags.admin.winners.store', { experiment: props.experiment.id }), { version });
}
</script>

<template>
    <PageMeta :title="experiment.name" />
    <PageActions>
        <ConfirmDelete
            :url="route('feature_flags.admin.experiments.destroy', { experiment: experiment.id })"
            :title="t('Remove the :name experiment?', { name: experiment.name })"
            :description="t(`Its counts are deleted, and its blocks show their first version. This can’t be undone.`)"
        />
    </PageActions>

    <p class="mb-4 max-w-2xl text-sm text-muted">
        {{ t('Key :key. Success is reaching :goal.', { key: experiment.key, goal: experiment.goal }) }}
        <template v-if="!running">
            {{ t('Ended: version :version was kept.', { version: letter(experiment.winner ?? 0) }) }}
        </template>
    </p>

    <div class="max-w-3xl overflow-x-auto rounded-lg border border-default">
        <table class="w-full text-sm">
            <thead class="text-left text-muted">
                <tr>
                    <th class="px-4 py-2 font-medium">{{ t('Version') }}</th>
                    <th class="px-4 py-2 text-right font-medium">{{ t('Visitors') }}</th>
                    <th class="px-4 py-2 text-right font-medium">{{ t('Reached the goal') }}</th>
                    <th class="px-4 py-2 text-right font-medium">{{ t('Rate') }}</th>
                    <th class="px-4 py-2 text-right font-medium">{{ t('Chance it beats A') }}</th>
                    <th v-if="running" />
                </tr>
            </thead>
            <tbody>
                <tr v-for="result in results" :key="result.version" class="border-t border-default">
                    <td class="px-4 py-2 font-medium">{{ letter(result.version) }}</td>
                    <td class="px-4 py-2 text-right tabular-nums">{{ n(result.visitors) }}</td>
                    <td class="px-4 py-2 text-right tabular-nums">{{ n(result.conversions) }}</td>
                    <td class="px-4 py-2 text-right tabular-nums">{{ percent(result.rate) }}</td>
                    <td class="px-4 py-2 text-right tabular-nums">
                        {{ result.chance === null ? '–' : percent(result.chance) }}
                    </td>
                    <td v-if="running" class="px-4 py-2 text-right">
                        <UButton
                            :label="t('Keep :version', { version: letter(result.version) })"
                            size="xs"
                            color="neutral"
                            variant="outline"
                            @click="keep(result.version)"
                        />
                    </td>
                </tr>
                <tr v-if="results.length === 0">
                    <td colspan="6" class="px-4 py-6 text-center text-muted">
                        {{ t('Nobody has seen it yet.') }}
                    </td>
                </tr>
            </tbody>
        </table>
    </div>
    <p class="mt-2 max-w-3xl text-xs text-muted">
        {{
            t(
                'Wait for a chance above 95% (or below 5%) and a few hundred visitors per version before you choose. Keeping a version puts it in the pages for everyone; the pages before are in their revisions.',
            )
        }}
    </p>

    <h2 class="mt-8 mb-3 font-semibold text-highlighted">{{ t('On pages') }}</h2>
    <ul v-if="pages.length" class="space-y-1 text-sm">
        <li v-for="item in pages" :key="item.id">
            <ULink :to="route('pages.admin.pages.edit', { page: item.id })" class="text-primary">
                {{ item.title }}
            </ULink>
        </li>
    </ul>
    <p v-else class="text-sm text-muted">{{ t('No page has its block yet.') }}</p>
</template>
