<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { NotificationKindChoice, NotificationView, Paginated } from '@/shared/types';

// Someone's own notifications and which kinds they get where
// (modules/notifications/src/admin/notifications.rs).
const props = defineProps<{
    notifications: Paginated<NotificationView>;
    unread: number;
    choices: NotificationKindChoice[];
    digest: boolean;
}>();

const { t, locale } = useI18n();

const form = useForm({
    choices: Object.fromEntries(
        props.choices.map((choice) => [choice.key, { in_app: choice.in_app, mail: choice.mail }]),
    ),
    digest: props.digest,
});

function save(): void {
    form.put(route('notifications.admin.notification_choices.update'), { preserveScroll: true });
}

function readAll(): void {
    router.post(route('notifications.admin.notification_reads.store'), {}, { preserveScroll: true });
}

function open(notification: NotificationView): void {
    router.visit(route('notifications.admin.notifications.show', { notification: notification.id }));
}
</script>

<template>
    <PageMeta :title="t('Notifications')" />

    <div class="grid max-w-5xl gap-6 lg:grid-cols-[3fr_2fr]">
        <UCard>
            <template #header>
                <div class="flex items-center justify-between">
                    <h2 class="font-semibold">{{ t('Your notifications') }}</h2>
                    <UButton
                        v-if="unread"
                        :label="t('Mark all as read')"
                        size="sm"
                        color="neutral"
                        variant="outline"
                        @click="readAll"
                    />
                </div>
            </template>

            <p v-if="!notifications.data.length" class="text-muted">{{ t('Nothing yet.') }}</p>
            <ul v-else class="-my-2 divide-y divide-default">
                <li v-for="notification in notifications.data" :key="notification.id">
                    <button
                        type="button"
                        class="flex w-full gap-3 py-2 text-start text-sm hover:text-highlighted"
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

            <template v-if="notifications.last_page > 1" #footer>
                <UPagination
                    :page="notifications.current_page"
                    :total="notifications.total"
                    :items-per-page="30"
                    :to="(page: number) => `/admin/notifications?page=${page}`"
                />
            </template>
        </UCard>

        <UCard>
            <template #header>
                <h2 class="font-semibold">{{ t('What you hear about') }}</h2>
            </template>

            <form class="space-y-3" @submit.prevent="save">
                <table class="w-full text-sm">
                    <thead>
                        <tr class="text-start text-muted">
                            <th class="pb-2 text-start font-normal" />
                            <th class="pb-2 font-normal">{{ t('In the admin') }}</th>
                            <th class="pb-2 font-normal">{{ t('Email') }}</th>
                        </tr>
                    </thead>
                    <tbody>
                        <tr v-for="choice in choices" :key="choice.key" class="border-t border-default">
                            <td class="py-2 pe-2">{{ t(choice.label) }}</td>
                            <td class="py-2 text-center">
                                <UCheckbox
                                    v-model="form.choices[choice.key].in_app"
                                    :disabled="choice.required.includes('in_app')"
                                    :aria-label="`${t(choice.label)}: ${t('In the admin')}`"
                                    class="inline-flex"
                                />
                            </td>
                            <td class="py-2 text-center">
                                <UCheckbox
                                    v-model="form.choices[choice.key].mail"
                                    :disabled="choice.required.includes('mail')"
                                    :aria-label="`${t(choice.label)}: ${t('Email')}`"
                                    class="inline-flex"
                                />
                            </td>
                        </tr>
                    </tbody>
                </table>
                <USwitch
                    v-model="form.digest"
                    :label="t('One email a day')"
                    :description="t('Collect your emails into a daily digest instead of one email per notice.')"
                />
                <p class="text-xs text-muted">
                    {{ t('Security notices about your account are always emailed, straight away.') }}
                </p>
                <UButton type="submit" :label="t('Save')" :loading="form.processing" />
            </form>
        </UCard>
    </div>
</template>
