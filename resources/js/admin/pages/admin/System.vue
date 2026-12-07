<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import AdminLayout from '@/admin/layouts/AdminLayout.vue';
import { route } from '@/shared/routes';
import { useI18n } from '@/shared/i18n';

defineProps<{
    queue: { pending: number; failed: number };
    failed: { jobId: string; queue: string; error: string; failedAt: string }[];
    backups: { name: string; size: number }[];
}>();

const { t, locale } = useI18n();

function size(bytes: number): string {
    return bytes > 1024 * 1024
        ? `${(bytes / 1024 / 1024).toFixed(1)} MB`
        : `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

function retry(id: string): void {
    router.post(route('admin.system.retry', { job: id }), {}, { preserveScroll: true });
}

function forget(id: string): void {
    router.delete(route('admin.system.forget', { job: id }), { preserveScroll: true });
}

function backupNow(): void {
    router.post(route('admin.system.backup'), {}, { preserveScroll: true });
}
</script>

<template>
    <AdminLayout :title="t('System')">
        <div class="grid gap-4 sm:grid-cols-2">
            <UCard>
                <p class="text-sm text-muted">{{ t('Jobs waiting') }}</p>
                <p class="text-2xl font-semibold text-highlighted">{{ queue.pending }}</p>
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
                        <p class="text-sm text-highlighted">{{ job.error }}</p>
                        <p class="text-xs text-muted">
                            {{ job.queue }} · {{ new Date(job.failedAt).toLocaleString(locale) }}
                        </p>
                    </div>
                    <UButton
                        :label="t('Retry')"
                        icon="i-lucide-rotate-cw"
                        size="xs"
                        color="neutral"
                        variant="outline"
                        @click="retry(job.jobId)"
                    />
                    <UButton
                        :label="t('Discard')"
                        icon="i-lucide-trash-2"
                        size="xs"
                        color="error"
                        variant="ghost"
                        @click="forget(job.jobId)"
                    />
                </li>
            </ul>
            <p v-else class="text-sm text-muted">{{ t('Nothing has failed.') }}</p>
        </UCard>

        <UCard class="mt-6">
            <template #header>
                <div class="flex items-center justify-between">
                    <div>
                        <p class="font-medium text-highlighted">{{ t('Backups') }}</p>
                        <p class="text-sm text-muted">
                            {{ t('Daily at 03:30, plus any you start here. Downloads need your password.') }}
                        </p>
                    </div>
                    <UButton :label="t('Back up now')" icon="i-lucide-database-backup" @click="backupNow" />
                </div>
            </template>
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
    </AdminLayout>
</template>
