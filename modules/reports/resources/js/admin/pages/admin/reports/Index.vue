<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { ReportedSubject } from '@/shared/types';
import LocalTime from '@/shared/components/LocalTime.vue';

// What members reported, one card per subject (modules/reports/src/admin.rs). Each subject's module
// offers its own actions; "Leave it" and "Suspend the author" come from the reports module.
const props = defineProps<{
    subjects: ReportedSubject[];
    filter: 'open' | 'resolved';
    open: number;
    reasons: { key: string; label: string }[];
}>();

const { t } = useI18n();
const toast = useToast();
const status = ref(props.filter);

const tabs = computed(() => [
    { label: `${t('Open')} (${props.open})`, value: 'open' },
    { label: t('Resolved'), value: 'resolved' },
]);

function show(value: string | number): void {
    router.get(route('reports.admin.index'), { status: value }, { preserveScroll: true });
}

function reasonLabel(key: string): string {
    return props.reasons.find((reason) => reason.key === key)?.label ?? key;
}

// The subject and action being saved, for its spinner.
const busy = ref<string | null>(null);

// Suspending has its own route, which asks for the password first as Admin → Users does.
function resolve(subject: ReportedSubject, action: string): void {
    const options = {
        preserveScroll: true,
        onStart: () => (busy.value = `${subject.key}:${action}`),
        onFinish: () => (busy.value = null),
        onError: (errors: Record<string, string>) =>
            toast.add({ title: Object.values(errors)[0], color: 'error' as const }),
    };
    if (action === 'suspend') {
        router.post(route('reports.suspensions.store', { subject: subject.key }), {}, options);
    } else {
        router.put(route('reports.admin.update', { subject: subject.key }), { action }, options);
    }
}
</script>

<template>
    <PageMeta :title="t('Reports')" />
    <UTabs v-model="status" :items="tabs" :content="false" class="mb-4 w-full max-w-md" @update:model-value="show" />

    <p v-if="!subjects.length" class="text-muted">
        {{ filter === 'open' ? t('Nothing waiting. Reports members send show up here.') : t('Nothing here.') }}
    </p>

    <div class="max-w-3xl space-y-3">
        <UCard v-for="subject in subjects" :key="subject.key">
            <div class="mb-2 flex flex-wrap items-baseline gap-x-2 text-sm">
                <UBadge color="neutral" variant="subtle">{{ subject.kindTitle }}</UBadge>
                <strong class="text-highlighted">{{ subject.title ?? t('No longer there') }}</strong>
            </div>
            <p v-if="subject.author" class="mb-2 text-sm text-muted">
                {{ t('By :author', { author: subject.author }) }}
            </p>
            <p v-if="subject.excerpt" class="mb-3 border-s-2 border-default ps-3 text-sm whitespace-pre-line">
                {{ subject.excerpt }}
            </p>
            <p class="text-sm">
                {{
                    subject.count === 1
                        ? t(':count report', { count: subject.count })
                        : t(':count reports', { count: subject.count })
                }}:
                <span v-for="(count, reason, index) in subject.reasons" :key="reason">
                    {{ index ? ', ' : '' }}{{ reasonLabel(String(reason)) }} ({{ count }})
                </span>
                <span class="text-muted"> · {{ t('first') }} <LocalTime :value="subject.firstReportedAt" /></span>
            </p>
            <ul v-if="subject.notes.length" class="mt-2 list-disc space-y-1 ps-5 text-sm text-muted">
                <li v-for="(note, index) in subject.notes" :key="index" class="whitespace-pre-line">{{ note }}</li>
            </ul>
            <p v-if="subject.url" class="mt-2 text-sm">
                <ULink :to="subject.url" target="_blank">{{ t('See it on the site') }}</ULink>
            </p>

            <p v-if="filter === 'resolved'" class="mt-3 text-sm text-muted">
                {{ t('Resolved: :action', { action: subject.resolution ?? '' }) }}
            </p>
            <div v-else class="mt-3 flex flex-wrap gap-2">
                <UButton
                    v-for="action in subject.actions"
                    :key="action.key"
                    :label="action.title"
                    :color="action.key === 'suspend' ? 'error' : 'primary'"
                    :variant="action.key === 'suspend' ? 'outline' : 'solid'"
                    size="sm"
                    :loading="busy === `${subject.key}:${action.key}`"
                    @click="resolve(subject, action.key)"
                />
                <UButton
                    :label="t('Leave it')"
                    color="neutral"
                    variant="outline"
                    size="sm"
                    :loading="busy === `${subject.key}:none`"
                    @click="resolve(subject, 'none')"
                />
            </div>
        </UCard>
    </div>
</template>
