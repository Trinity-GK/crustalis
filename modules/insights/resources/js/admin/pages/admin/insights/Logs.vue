<script setup lang="ts">
import PageMeta from '@/admin/components/PageMeta.vue';
import { router } from '@inertiajs/vue3';
import { ref } from 'vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { InsightLogEntry } from '@/shared/types';

// Server side: modules/insights/src/admin.rs (logs) and logs.rs.
const props = defineProps<{
    written: boolean;
    days: string[];
    day: string | null;
    level: string;
    search: string;
    entries: InsightLogEntry[];
    shown: number;
}>();

const { t } = useI18n();

const day = ref(props.day ?? undefined);
const level = ref(props.level);
const search = ref(props.search);

const levels = [
    { value: 'error', label: 'error' },
    { value: 'warn', label: 'warn' },
    { value: 'info', label: 'info' },
    { value: 'debug', label: 'debug' },
    { value: 'trace', label: 'trace' },
];

function apply(): void {
    router.get(
        route('insights.admin.logs'),
        { day: day.value, level: level.value, search: search.value || undefined },
        { preserveState: true, preserveScroll: true },
    );
}

const colors: Record<string, 'error' | 'warning' | 'info' | 'neutral'> = {
    error: 'error',
    warn: 'warning',
    info: 'info',
};
</script>

<template>
    <PageMeta :title="t('Log')" />

    <UAlert
        v-if="!written"
        class="mb-4"
        color="info"
        variant="subtle"
        icon="i-lucide-info"
        :title="t(`The log isn’t written to a file`)"
        :description="
            t(
                `Add daily to LOG_CHANNEL (for example LOG_CHANNEL=stderr,daily) to keep a copy here. Until then the log goes to the server’s output.`,
            )
        "
    />

    <form class="mb-4 flex flex-wrap items-end gap-2" @submit.prevent="apply">
        <UFormField :label="t('Day')">
            <USelect v-model="day" :items="days" class="w-40" :disabled="days.length === 0" />
        </UFormField>
        <UFormField :label="t('From level')">
            <USelect v-model="level" :items="levels" class="w-32" />
        </UFormField>
        <UFormField :label="t('Containing')">
            <UInput v-model="search" type="search" class="w-64" />
        </UFormField>
        <UButton type="submit" :label="t('Show')" />
    </form>

    <p class="mb-2 text-xs text-muted">{{ t('Newest first, at most :count lines.', { count: String(shown) }) }}</p>

    <p v-if="entries.length === 0" class="rounded-lg border border-default p-4 text-sm text-muted">
        {{ t('Nothing to show.') }}
    </p>
    <ol v-else class="divide-y divide-default rounded-lg border border-default font-mono text-xs">
        <li v-for="(entry, index) in entries" :key="index" class="flex gap-3 p-2">
            <UBadge :color="colors[entry.level] ?? 'neutral'" variant="subtle" size="sm" class="h-fit shrink-0">
                {{ entry.level }}
            </UBadge>
            <div class="min-w-0">
                <p class="break-words whitespace-pre-wrap">{{ entry.message }}</p>
                <p class="mt-0.5 text-muted">
                    <time v-if="entry.time" :datetime="entry.time">{{ entry.time }}</time>
                    <span v-if="entry.context"> · {{ entry.context }}</span>
                </p>
            </div>
        </li>
    </ol>
</template>
