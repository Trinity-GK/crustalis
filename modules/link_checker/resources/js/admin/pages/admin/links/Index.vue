<script setup lang="ts">
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { router } from '@inertiajs/vue3';
import { ref } from 'vue';
import type { LinkReport } from '@/shared/types';
import { useI18n } from '@/shared/i18n';
import LocalTime from '@/shared/components/LocalTime.vue';
import Placeholders from '@/shared/components/Placeholders.vue';

defineProps<{ reports: LinkReport[]; checked: number; lastChecked: string | null }>();

const { t } = useI18n();
const checking = ref(false);

function checkNow() {
    router.post(
        '/admin/links/checks',
        {},
        {
            preserveScroll: true,
            onStart: () => (checking.value = true),
            onFinish: () => (checking.value = false),
        },
    );
}
</script>

<template>
    <PageMeta :title="t('Broken links')" />
    <PageActions>
        <UButton :label="t('Check now')" icon="i-lucide-refresh-cw" :loading="checking" @click="checkNow" />
    </PageActions>

    <p class="mb-4 max-w-3xl text-sm text-muted">
        {{
            t(
                'Links in published pages are checked every day: links within the site against its pages, other sites by asking them. Fix a link in the pages listed next to it.',
            )
        }}
        <template v-if="lastChecked">
            <Placeholders :text="t(':count links, last checked :when.')">
                <template #count>{{ checked }}</template>
                <template #when><LocalTime :value="lastChecked" /></template>
            </Placeholders>
        </template>
    </p>

    <ul v-if="reports.length" class="divide-y divide-default rounded-lg border border-default">
        <li v-for="report in reports" :key="report.link.id" class="space-y-1 p-3 text-sm">
            <div class="flex flex-wrap items-center gap-2">
                <UBadge
                    :label="report.link.status === 'broken' ? t('Broken') : t('Moved')"
                    :color="report.link.status === 'broken' ? 'error' : 'warning'"
                    variant="subtle"
                    size="sm"
                />
                <span class="font-mono text-xs break-all text-highlighted">{{ report.link.url }}</span>
                <span v-if="report.link.status_code" class="text-xs text-muted">{{ report.link.status_code }}</span>
            </div>
            <p v-if="report.link.note" class="text-xs text-muted">{{ report.link.note }}</p>
            <div class="flex flex-wrap gap-2">
                <ULink
                    v-for="page in report.pages"
                    :key="page.id"
                    :to="`/admin/pages/${page.id}/edit`"
                    class="text-xs text-primary"
                >
                    {{ page.title }}
                </ULink>
            </div>
        </li>
    </ul>
    <p v-else class="text-sm text-muted">{{ t('No broken links.') }}</p>
</template>
