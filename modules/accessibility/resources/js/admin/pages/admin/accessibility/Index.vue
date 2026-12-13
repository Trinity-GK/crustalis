<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { ref } from 'vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import LocalTime from '@/shared/components/LocalTime.vue';
import Placeholders from '@/shared/components/Placeholders.vue';
import { useI18n } from '@/shared/i18n';
import type { AccessibilityPage, ContrastPair, ThemeContrast } from '@/shared/types';

// Server side: modules/accessibility/src/admin/accessibility.rs.
defineProps<{
    pages: AccessibilityPage[];
    lastChecked: string | null;
    checkedPages: number;
    theme: ThemeContrast;
    declaresLanguage: boolean;
}>();

const { t } = useI18n();
const checking = ref(false);

function checkNow(): void {
    router.post(
        '/admin/accessibility/checks',
        {},
        { preserveScroll: true, onStart: () => (checking.value = true), onFinish: () => (checking.value = false) },
    );
}

function failing(pairs: ContrastPair[]): number {
    return pairs.filter((pair) => !pair.passes).length;
}
</script>

<template>
    <PageMeta :title="t('Accessibility')" />
    <PageActions>
        <UButton :label="t('Check now')" icon="i-lucide-refresh-cw" :loading="checking" @click="checkNow" />
    </PageActions>

    <p class="mb-4 max-w-3xl text-sm text-muted">
        {{
            t(
                'Every live page is checked as the site shows it, every day and each time it’s saved: alt text, links and buttons without words, heading levels and form labels.',
            )
        }}
        <template v-if="lastChecked">
            <Placeholders :text="t(':count pages, last checked :when.')">
                <template #count>{{ checkedPages }}</template>
                <template #when><LocalTime :value="lastChecked" /></template>
            </Placeholders>
        </template>
    </p>

    <UAlert
        v-if="!declaresLanguage"
        class="mb-4 max-w-3xl"
        color="error"
        variant="subtle"
        icon="i-lucide-languages"
        :title="t('The site’s pages don’t say what language they’re in')"
        :description="
            t('Add lang to the html tag in resources/views/site.html, so screen readers pronounce the text right.')
        "
    />

    <h2 class="mb-2 text-base font-semibold text-highlighted">{{ t('Pages') }}</h2>
    <ul v-if="pages.length" class="mb-8 divide-y divide-default rounded-lg border border-default">
        <li v-for="page in pages" :key="page.id" class="space-y-2 p-3 text-sm">
            <ULink :to="page.editUrl" class="font-medium text-primary">{{ page.title }}</ULink>
            <ul class="space-y-1.5">
                <li v-for="(problem, index) in page.problems" :key="index" class="flex items-start gap-2">
                    <UBadge
                        :label="problem.severity === 'error' ? t('Fix') : t('Check')"
                        :color="problem.severity === 'error' ? 'error' : 'warning'"
                        variant="subtle"
                        size="sm"
                        class="mt-0.5 shrink-0"
                    />
                    <div class="min-w-0">
                        <p class="break-words text-highlighted">
                            {{ problem.message }}
                            <UBadge :label="problem.locale" color="neutral" variant="outline" size="sm" class="ms-1" />
                        </p>
                        <p class="text-xs text-muted">{{ problem.hint }}</p>
                    </div>
                </li>
            </ul>
        </li>
    </ul>
    <p v-else class="mb-8 text-sm text-muted">{{ lastChecked ? t('No problems found.') : t('Not checked yet.') }}</p>

    <h2 class="mb-1 text-base font-semibold text-highlighted">{{ t('Theme contrast') }}</h2>
    <p class="mb-3 max-w-3xl text-sm text-muted">
        {{
            t(
                'The site’s colours from its stylesheet, against WCAG AA: text needs 4.5 to 1 against its background. Change them in resources/css/site.css; the next build is checked.',
            )
        }}
    </p>
    <div class="grid max-w-4xl gap-4 md:grid-cols-2">
        <UCard v-for="mode in ['light', 'dark'] as const" :key="mode">
            <template #header>
                <div class="flex items-center justify-between gap-2">
                    <span class="font-medium">{{ mode === 'light' ? t('Light') : t('Dark') }}</span>
                    <UBadge
                        v-if="failing(theme[mode])"
                        :label="t(':count too faint', { count: String(failing(theme[mode])) })"
                        color="error"
                        variant="subtle"
                    />
                    <UBadge v-else :label="t('All pass')" color="success" variant="subtle" />
                </div>
            </template>
            <table class="w-full text-sm">
                <tbody>
                    <tr v-for="pair in theme[mode]" :key="pair.label">
                        <td class="py-1 pe-2">
                            <span
                                class="inline-block rounded px-1.5 py-0.5 font-medium"
                                :style="{ color: pair.text, backgroundColor: pair.background }"
                                aria-hidden="true"
                                >Aa</span
                            >
                        </td>
                        <td class="py-1">{{ t(pair.label) }}</td>
                        <td class="py-1 text-end font-mono tabular-nums">{{ pair.ratio.toFixed(2) }}:1</td>
                        <td class="py-1 ps-2 text-end">
                            <UIcon
                                :name="pair.passes ? 'i-lucide-check' : 'i-lucide-x'"
                                :class="pair.passes ? 'text-success' : 'text-error'"
                                :aria-label="pair.passes ? t('Passes') : t('Too faint')"
                            />
                        </td>
                    </tr>
                </tbody>
            </table>
        </UCard>
    </div>
</template>
