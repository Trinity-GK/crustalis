<script setup lang="ts">
import PageMeta from '@/admin/components/PageMeta.vue';
import UpdateNotice from '@/admin/components/UpdateNotice.vue';
import type { BackupFile, FailedJob, ModuleCheck, UpdateStatus } from '@/shared/types';
import type { OffsiteStatus } from '@/shared/generated/OffsiteStatus';
import { router } from '@inertiajs/vue3';
import { route } from '@/shared/routes';
import { useI18n } from '@/shared/i18n';
import LocalTime from '@/shared/components/LocalTime.vue';
import { ref } from 'vue';

defineProps<{
    // `pending` is null when the queue isn't the database (Redis and SQS keep waiting jobs elsewhere).
    queue: { pending: number | null; failed: number };
    failed: FailedJob[];
    backups: BackupFile[];
    // Null unless BACKUP_OFFSITE_DISK is set.
    offsite: { disk: string; encrypted: boolean; last: OffsiteStatus | null } | null;
    version: string;
    update: UpdateStatus;
    // Configuration problems installed modules report (`Module::checks`), also logged at startup.
    checks: ModuleCheck[];
}>();

const { t, locale } = useI18n();

function size(bytes: number): string {
    return bytes > 1024 * 1024
        ? `${(bytes / 1024 / 1024).toFixed(1)} MB`
        : `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

function when(at: string): string {
    return new Date(at).toLocaleString(locale.value);
}

// Which action is running ("retry:<id>", "forget:<id>", "backup"), for its spinner.
const busy = ref<string | null>(null);
const working = (action: string) => ({
    preserveScroll: true,
    onStart: () => (busy.value = action),
    onFinish: () => (busy.value = null),
});

function retry(id: string): void {
    router.post(route('admin.system.retry', { job: id }), {}, working(`retry:${id}`));
}

// A discarded job is gone for good: whatever it was doing (an email, a newsletter) won't happen.
const discarding = ref<FailedJob | null>(null);

function forget(): void {
    const job = discarding.value;
    if (!job) return;
    router.delete(route('admin.system.forget', { job: job.jobId }), {
        ...working(`forget:${job.jobId}`),
        onSuccess: () => (discarding.value = null),
    });
}

function backupNow(): void {
    router.post(route('admin.system.backup'), {}, working('backup'));
}
</script>

<template>
    <PageMeta :title="t('System')" />
    <UpdateNotice :status="update" class="mb-6" />
    <UCard v-if="checks.length" class="mb-6">
        <template #header>
            <p class="font-medium text-highlighted">{{ t('Module checks') }}</p>
            <p class="text-sm text-muted">{{ t('Problems installed modules found in their configuration.') }}</p>
        </template>
        <ul class="divide-y divide-default">
            <li v-for="(check, index) in checks" :key="index" class="flex items-start gap-3 py-2 text-sm">
                <UBadge
                    :color="check.level === 'error' ? 'error' : check.level === 'warning' ? 'warning' : 'neutral'"
                    variant="subtle"
                >
                    {{ check.level === 'error' ? t('Error') : check.level === 'warning' ? t('Warning') : t('Note') }}
                </UBadge>
                <span class="font-medium text-highlighted">{{ check.module }}</span>
                <span class="text-muted">{{ check.message }}</span>
            </li>
        </ul>
    </UCard>
    <div class="grid gap-4 sm:grid-cols-2">
        <UCard>
            <p class="text-sm text-muted">{{ t('Jobs waiting') }}</p>
            <p class="text-2xl font-semibold text-highlighted">{{ queue.pending ?? '—' }}</p>
        </UCard>
        <UCard>
            <p class="text-sm text-muted">{{ t('Failed jobs') }}</p>
            <p class="text-2xl font-semibold" :class="queue.failed ? 'text-error' : 'text-highlighted'">
                {{ queue.failed }}
            </p>
        </UCard>
    </div>

    <UCard class="mt-6">
        <template #header>
            <p class="font-medium text-highlighted">{{ t('Failed jobs') }}</p>
            <p class="text-sm text-muted">{{ t('Emails and other background work that ran out of retries.') }}</p>
        </template>
        <ul v-if="failed.length" class="divide-y divide-default">
            <li v-for="job in failed" :key="job.jobId" class="flex items-start gap-3 py-3">
                <div class="min-w-0 flex-1">
                    <p v-if="job.name" class="text-sm font-medium text-highlighted">{{ job.name }}</p>
                    <p class="text-sm" :class="job.name ? 'text-muted' : 'text-highlighted'">{{ job.error }}</p>
                    <p class="text-xs text-muted">{{ job.queue }} · <LocalTime :value="job.failedAt" /></p>
                </div>
                <UButton
                    :label="t('Retry')"
                    icon="i-lucide-rotate-cw"
                    size="xs"
                    color="neutral"
                    variant="outline"
                    :loading="busy === `retry:${job.jobId}`"
                    @click="retry(job.jobId)"
                />
                <UButton
                    :label="t('Discard')"
                    icon="i-lucide-trash-2"
                    size="xs"
                    color="error"
                    variant="ghost"
                    @click="discarding = job"
                />
            </li>
        </ul>
        <p v-else class="text-sm text-muted">{{ t('Nothing has failed.') }}</p>
    </UCard>

    <UModal
        :open="discarding !== null"
        :title="t('Discard this job?')"
        :description="
            t(
                'It won\'t run again: whatever it was doing, such as sending an email, won\'t happen. Retry it instead if it should.',
            )
        "
        @update:open="(open: boolean) => !open && (discarding = null)"
    >
        <template #footer>
            <div class="flex w-full justify-end gap-2">
                <UButton :label="t('Cancel')" color="neutral" variant="outline" @click="discarding = null" />
                <UButton
                    :label="t('Discard')"
                    color="error"
                    :loading="busy === `forget:${discarding?.jobId}`"
                    @click="forget"
                />
            </div>
        </template>
    </UModal>

    <UCard class="mt-6">
        <template #header>
            <div class="flex items-center justify-between">
                <div>
                    <p class="font-medium text-highlighted">{{ t('Backups') }}</p>
                    <p class="text-sm text-muted">
                        {{ t('Daily at 03:30, plus any you start here. Downloads need your password.') }}
                    </p>
                </div>
                <UButton
                    :label="t('Back up now')"
                    icon="i-lucide-database-backup"
                    :loading="busy === 'backup'"
                    @click="backupNow"
                />
            </div>
        </template>
        <UAlert
            v-if="offsite"
            class="mb-4"
            :color="offsite.last && !offsite.last.ok ? 'error' : offsite.last ? 'success' : 'neutral'"
            variant="subtle"
            :icon="offsite.last && !offsite.last.ok ? 'i-lucide-cloud-alert' : 'i-lucide-cloud-upload'"
            :title="
                offsite.last
                    ? offsite.last.ok
                        ? t('Last off-site copy: :name, :when', {
                              name: offsite.last.name,
                              when: when(offsite.last.at),
                          })
                        : t('The last off-site copy failed (:when)', { when: when(offsite.last.at) })
                    : t('Off-site copies go to :disk; none has been made yet.', { disk: offsite.disk })
            "
            :description="
                [
                    offsite.last && !offsite.last.ok ? offsite.last.error : '',
                    offsite.encrypted ? t('Encrypted before upload.') : t('Not encrypted: set BACKUP_ENCRYPTION_KEY.'),
                ]
                    .filter(Boolean)
                    .join(' ')
            "
        />
        <ul v-if="backups.length" class="divide-y divide-default">
            <li v-for="backup in backups" :key="backup.name" class="flex items-center justify-between py-2 text-sm">
                <span class="font-mono">{{ backup.name }}</span>
                <span class="flex items-center gap-3">
                    <span class="text-muted">{{ size(backup.size) }}</span>
                    <UButton
                        :label="t('Download')"
                        icon="i-lucide-download"
                        size="xs"
                        color="neutral"
                        variant="ghost"
                        :href="route('admin.system.download', { name: backup.name })"
                        external
                    />
                </span>
            </li>
        </ul>
        <p v-else class="text-sm text-muted">{{ t('No backups yet.') }}</p>
    </UCard>
</template>
