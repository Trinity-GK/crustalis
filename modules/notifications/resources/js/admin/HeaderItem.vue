<script setup lang="ts">
import { router, usePage } from '@inertiajs/vue3';
import { computed, onMounted, ref } from 'vue';
import { useI18n } from '@/shared/i18n';
import { useRealtime } from '@/shared/realtime';
import { route } from '@/shared/routes';
import type { NotificationSummary, NotificationView } from '@/shared/types';

// The bell in the admin's top bar (modules/notifications/src/admin/notification_summary.rs). It
// loads the unread count and latest notifications, and reloads when the server says the count
// changed on this person's own channel.
const page = usePage();
const { t, locale } = useI18n();

const enabled = computed(() => (page.props.modules.notifications as { enabled?: boolean } | undefined)?.enabled);
const userId = computed(() => page.props.auth.user?.id);
const summary = ref<NotificationSummary>({ unread: 0, latest: [] });

async function load(): Promise<void> {
    try {
        const response = await fetch(route('notifications.admin.notification_summary.show'), {
            headers: { Accept: 'application/json' },
        });
        if (response.ok) summary.value = (await response.json()) as NotificationSummary;
    } catch {
        // Offline for a moment: the next change or page load tries again.
    }
}

onMounted(() => {
    if (enabled.value) void load();
});

if (enabled.value && userId.value) {
    useRealtime(`notifications.${userId.value}`, 'NotificationsChanged', () => void load());
}

function open(notification: NotificationView): void {
    router.visit(route('notifications.admin.notifications.show', { notification: notification.id }));
}

function readAll(): void {
    router.post(route('notifications.admin.notification_reads.store'), {}, { preserveScroll: true, onSuccess: load });
}

const badge = computed(() => (summary.value.unread > 99 ? '99+' : String(summary.value.unread)));
</script>

<template>
    <UPopover v-if="enabled" :content="{ align: 'end' }">
        <UChip :show="summary.unread > 0" :text="badge" size="3xl" color="error" inset>
            <UButton
                icon="i-lucide-bell"
                color="neutral"
                variant="ghost"
                :aria-label="
                    summary.unread ? t('Notifications (:count unread)', { count: summary.unread }) : t('Notifications')
                "
            />
        </UChip>

        <template #content>
            <div class="w-80">
                <div class="flex items-center justify-between border-b border-default px-3 py-2">
                    <span class="text-sm font-semibold">{{ t('Notifications') }}</span>
                    <UButton
                        v-if="summary.unread"
                        :label="t('Mark all as read')"
                        size="xs"
                        color="neutral"
                        variant="link"
                        @click="readAll"
                    />
                </div>

                <p v-if="!summary.latest.length" class="px-3 py-6 text-center text-sm text-muted">
                    {{ t('Nothing yet.') }}
                </p>
                <ul v-else class="max-h-96 overflow-y-auto">
                    <li v-for="notification in summary.latest" :key="notification.id">
                        <button
                            type="button"
                            class="flex w-full gap-2 px-3 py-2 text-start text-sm hover:bg-elevated"
                            @click="open(notification)"
                        >
                            <span
                                class="mt-1.5 size-2 shrink-0 rounded-full"
                                :class="notification.read ? 'bg-transparent' : 'bg-primary'"
                            />
                            <span class="min-w-0 flex-1">
                                <span class="block" :class="notification.read ? 'text-muted' : 'text-highlighted'">
                                    {{ notification.text }}
                                </span>
                                <span class="text-xs text-muted">
                                    {{ new Date(notification.created_at).toLocaleString(locale) }}
                                </span>
                            </span>
                        </button>
                    </li>
                </ul>

                <div class="border-t border-default px-3 py-2">
                    <ULink :to="route('notifications.admin.notifications.index')" class="text-sm">
                        {{ t('All notifications and settings') }}
                    </ULink>
                </div>
            </div>
        </template>
    </UPopover>
</template>
