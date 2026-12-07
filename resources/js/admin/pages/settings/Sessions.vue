<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import AdminAccountLayout from '@/admin/layouts/AdminAccountLayout.vue';
import type { BrowserSession } from '@/shared/types';
import { useI18n } from '@/shared/i18n';

defineProps<{ sessions: BrowserSession[] }>();

const others = useForm({ current_password: '' });

function signOut(session: BrowserSession): void {
    router.delete(`/settings/sessions/${session.id}`, { preserveScroll: true });
}

const { t, locale } = useI18n();
</script>

<template>
    <AdminAccountLayout
        :title="t('Sessions')"
        :description="t('Where you\'re signed in. Sign out anything you don\'t recognise.')"
    >
        <div class="space-y-6">
            <ul class="divide-y divide-default rounded-lg border border-default">
                <li v-for="session in sessions" :key="session.id" class="flex items-center gap-3 p-3">
                    <UIcon name="i-lucide-monitor-smartphone" class="size-5 text-muted" />
                    <div class="min-w-0 flex-1">
                        <p class="flex items-center gap-2 text-sm font-medium">
                            {{ session.device }}
                            <UBadge v-if="session.isCurrent" :label="t('This device')" variant="subtle" size="sm" />
                        </p>
                        <p class="text-xs text-muted">
                            {{ session.ipAddress ?? t('Unknown location') }} ·
                            {{ t('Last active :date', { date: new Date(session.lastActive).toLocaleString(locale) }) }}
                        </p>
                    </div>
                    <UButton
                        v-if="!session.isCurrent"
                        :label="t('Sign out')"
                        icon="i-lucide-log-out"
                        color="neutral"
                        variant="ghost"
                        size="sm"
                        @click="signOut(session)"
                    />
                </li>
            </ul>

            <UCard>
                <template #header>
                    <p class="font-medium text-highlighted">{{ t('Sign out everywhere else') }}</p>
                </template>
                <form
                    class="space-y-3"
                    @submit.prevent="
                        others.delete('/settings/sessions', { preserveScroll: true, onFinish: () => others.reset() })
                    "
                >
                    <UFormField :label="t('Current password')" :error="others.errors.current_password">
                        <UInput
                            v-model="others.current_password"
                            type="password"
                            autocomplete="current-password"
                            class="w-full"
                        />
                    </UFormField>
                    <UButton
                        type="submit"
                        :label="t('Sign out other devices')"
                        color="neutral"
                        variant="outline"
                        :loading="others.processing"
                    />
                </form>
            </UCard>
        </div>
    </AdminAccountLayout>
</template>
