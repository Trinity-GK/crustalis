<script setup lang="ts">
import { computed } from 'vue';
import AdminLayout from '@/admin/layouts/AdminLayout.vue';
import type { Approval, AuditEntry } from '@/shared/types';
import { LANGUAGE_NAMES, useI18n } from '@/shared/i18n';

const props = defineProps<{
    stats: { users: number; pages: number; published: number; media: number };
    activity: AuditEntry[];
    approvals: Approval[];
}>();

const { t, locale } = useI18n();

const cards = computed(() => [
    { label: t('Users'), value: props.stats.users, icon: 'i-lucide-users' },
    { label: t('Pages'), value: props.stats.pages, icon: 'i-lucide-file-text' },
    { label: t('Published'), value: props.stats.published, icon: 'i-lucide-globe' },
    { label: t('Images'), value: props.stats.media, icon: 'i-lucide-image' },
]);
</script>

<template>
    <AdminLayout :title="t('Overview')">
        <div class="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
            <UCard v-for="card in cards" :key="card.icon">
                <div class="flex items-center gap-3">
                    <UIcon :name="card.icon" class="size-6 text-primary" />
                    <div>
                        <p class="text-sm text-muted">{{ card.label }}</p>
                        <p class="text-2xl font-semibold text-highlighted">{{ card.value }}</p>
                    </div>
                </div>
            </UCard>
        </div>

        <UCard v-if="approvals.length" class="mt-6">
            <template #header>
                <p class="font-medium text-highlighted">{{ t('Waiting for your approval') }}</p>
            </template>
            <ul class="divide-y divide-default">
                <li
                    v-for="approval in approvals"
                    :key="`${approval.pageId}-${approval.locale}`"
                    class="flex items-center justify-between gap-4 py-2 text-sm"
                >
                    <div class="min-w-0">
                        <ULink :to="`/admin/pages/${approval.pageId}/edit`" class="font-medium text-highlighted">
                            {{ approval.pageTitle }}
                        </ULink>
                        <p class="text-xs text-muted">
                            {{ approval.locale ? (LANGUAGE_NAMES[approval.locale] ?? approval.locale) : t('Original') }}
                            · {{ approval.authorName ?? t('Unknown') }}
                        </p>
                    </div>
                    <span class="shrink-0 text-xs text-muted">{{
                        new Date(approval.updatedAt).toLocaleString(locale)
                    }}</span>
                </li>
            </ul>
        </UCard>

        <UCard class="mt-6">
            <template #header>
                <p class="font-medium text-highlighted">{{ t('Recent activity') }}</p>
            </template>
            <ul v-if="activity.length" class="divide-y divide-default">
                <li
                    v-for="entry in activity"
                    :key="entry.id"
                    class="flex items-center justify-between gap-4 py-2 text-sm"
                >
                    <span>{{ entry.description }}</span>
                    <span class="shrink-0 text-xs text-muted">{{
                        new Date(entry.created_at).toLocaleString(locale)
                    }}</span>
                </li>
            </ul>
            <p v-else class="text-sm text-muted">{{ t('Nothing yet.') }}</p>
        </UCard>
    </AdminLayout>
</template>
