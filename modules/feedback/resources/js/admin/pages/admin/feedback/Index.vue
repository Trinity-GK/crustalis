<script setup lang="ts">
import PageMeta from '@/admin/components/PageMeta.vue';
import LocalTime from '@/shared/components/LocalTime.vue';
import { useI18n } from '@/shared/i18n';
import type { HelpfulPage, PollReport } from '@/shared/types';

// Server side: modules/feedback/src/admin.rs.
defineProps<{ pages: HelpfulPage[]; polls: PollReport[] }>();

const { t } = useI18n();

function percent(part: number, whole: number): number {
    return whole ? Math.round((part / whole) * 100) : 0;
}
</script>

<template>
    <PageMeta :title="t('Feedback')" />

    <p class="mb-6 max-w-3xl text-sm text-muted">
        {{
            t(
                'Answers to “Was this page helpful?” and the results of every poll. Each visitor counts once a day, or once with an account. Choose which pages ask under Admin → Settings → Feedback, or for one page in its editor.',
            )
        }}
    </p>

    <h2 class="mb-2 text-base font-semibold text-highlighted">{{ t('Least helpful first') }}</h2>
    <ul v-if="pages.length" class="mb-8 divide-y divide-default rounded-lg border border-default">
        <li v-for="page in pages" :key="page.id" class="space-y-2 p-3 text-sm">
            <div class="flex flex-wrap items-center gap-3">
                <ULink :to="page.editUrl" class="font-medium text-primary">{{ page.title }}</ULink>
                <UBadge
                    :label="
                        t(':percent% helpful', {
                            percent: String(percent(page.helpful, page.helpful + page.notHelpful)),
                        })
                    "
                    :color="page.notHelpful > page.helpful ? 'error' : 'success'"
                    variant="subtle"
                />
                <span class="text-xs text-muted">
                    {{ t('Yes: :yes · No: :no', { yes: String(page.helpful), no: String(page.notHelpful) }) }}
                </span>
            </div>
            <ul v-if="page.comments.length" class="space-y-1.5 border-s-2 border-default ps-3">
                <li v-for="answer in page.comments" :key="answer.id" class="flex items-start gap-2">
                    <UIcon
                        :name="answer.helpful ? 'i-lucide-thumbs-up' : 'i-lucide-thumbs-down'"
                        :class="answer.helpful ? 'text-success' : 'text-error'"
                        class="mt-0.5 size-4 shrink-0"
                        :aria-label="answer.helpful ? t('Helpful') : t('Not helpful')"
                    />
                    <p>
                        <span class="whitespace-pre-line text-highlighted">{{ answer.comment }}</span>
                        <span class="ms-2 text-xs text-muted">
                            <LocalTime :value="answer.createdAt" :options="{ dateStyle: 'medium' }" /> ·
                            {{ answer.locale }}
                        </span>
                    </p>
                </li>
            </ul>
        </li>
    </ul>
    <p v-else class="mb-8 text-sm text-muted">{{ t('No answers yet.') }}</p>

    <h2 class="mb-2 text-base font-semibold text-highlighted">{{ t('Polls') }}</h2>
    <div v-if="polls.length" class="grid max-w-4xl gap-4 md:grid-cols-2">
        <UCard v-for="report in polls" :key="`${report.pageId}-${report.poll.key}`">
            <template #header>
                <p class="font-medium">{{ report.poll.question }}</p>
                <ULink :to="report.editUrl" class="text-xs text-primary">{{ report.pageTitle }}</ULink>
            </template>
            <ul class="grid gap-2">
                <li v-for="(choice, at) in report.poll.choices" :key="at" class="grid gap-1">
                    <div class="flex justify-between gap-2 text-sm">
                        <span>{{ choice }}</span>
                        <span class="tabular-nums text-muted">
                            {{ report.results.counts[at] ?? 0 }} ·
                            {{ percent(report.results.counts[at] ?? 0, report.results.voters) }}%
                        </span>
                    </div>
                    <UProgress
                        :model-value="percent(report.results.counts[at] ?? 0, report.results.voters)"
                        size="sm"
                    />
                </li>
            </ul>
            <template #footer>
                <p class="text-xs text-muted">
                    {{ t('Votes: :count', { count: String(report.results.voters) }) }}
                    <template v-if="!report.poll.public_results"> · {{ t('Results shown to staff only') }}</template>
                    <template v-if="report.poll.multiple"> · {{ t('Several answers allowed') }}</template>
                </p>
            </template>
        </UCard>
    </div>
    <p v-else class="text-sm text-muted">{{ t('No polls on live pages. Add a Poll block to a page.') }}</p>
</template>
