<script setup lang="ts">
import { computed, ref } from 'vue';
import { router, useForm, usePage } from '@inertiajs/vue3';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { NotificationHookView, NotificationKindChoice, NotificationView, Paginated } from '@/shared/types';
import LocalTime from '@/shared/components/LocalTime.vue';

// Someone's own notifications and which kinds they get where
// (modules/notifications/src/admin/notifications.rs).
const props = defineProps<{
    notifications: Paginated<NotificationView>;
    unread: number;
    choices: NotificationKindChoice[];
    digest: boolean;
    hook: NotificationHookView | null;
}>();

const { t } = useI18n();
const page = usePage();

// The web_push module adds a Browser column once its keys are set; each browser is switched on
// from the top bar. Without the column nothing is sent for it, so it keeps following the bell.
const browser = computed(() => page.props.modules.web_push !== undefined);
// The sms module adds a Text message column once the reader's number is checked
// (Admin → Notifications → Phone number).
const sms = computed(() => page.props.modules.sms as { enabled?: boolean; phone?: string | null } | undefined);
const texts = computed(() => Boolean(sms.value?.enabled && sms.value?.phone));

const form = useForm({
    choices: Object.fromEntries(
        props.choices.map((choice) => [
            choice.key,
            {
                in_app: choice.in_app,
                mail: choice.mail,
                chat: choice.chat,
                ...(browser.value ? { push: choice.push } : {}),
                ...(texts.value ? { sms: choice.sms } : {}),
            },
        ]),
    ),
    digest: props.digest,
});

function save(): void {
    form.put(route('notifications.admin.notification_choices.update'), { preserveScroll: true });
}

// Kept out of the template: a `//` in a template attribute trips up vue-tsc.
const hookPlaceholder = 'https://hooks.slack.com/services/…';
const hookForm = useForm({ address: '' });

function saveHook(): void {
    hookForm.put(route('notifications.admin.notification_hooks.update'), {
        preserveScroll: true,
        onSuccess: () => hookForm.reset(),
    });
}

// Removing the address can't be undone here: it has to be pasted again from the chat app.
const confirmingRemoval = ref(false);
const removing = ref(false);

function removeHook(): void {
    router.delete(route('notifications.admin.notification_hooks.destroy'), {
        preserveScroll: true,
        onStart: () => (removing.value = true),
        onFinish: () => {
            removing.value = false;
            confirmingRemoval.value = false;
        },
    });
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
        <UCard class="self-start lg:row-span-2">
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
                            <LocalTime :value="notification.created_at" class="text-xs text-muted" />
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
                            <th class="px-1 pb-2 font-normal">{{ t('In the admin') }}</th>
                            <th class="px-1 pb-2 font-normal">{{ t('Email') }}</th>
                            <th v-if="hook" class="px-1 pb-2 font-normal">{{ t('Chat') }}</th>
                            <th v-if="browser" class="px-1 pb-2 font-normal">{{ t('Browser') }}</th>
                            <th v-if="texts" class="px-1 pb-2 font-normal">{{ t('Text message') }}</th>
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
                            <td v-if="hook" class="py-2 text-center">
                                <UCheckbox
                                    v-model="form.choices[choice.key].chat"
                                    :aria-label="`${t(choice.label)}: ${t('Chat')}`"
                                    class="inline-flex"
                                />
                            </td>
                            <td v-if="browser" class="py-2 text-center">
                                <UCheckbox
                                    v-model="form.choices[choice.key].push"
                                    :aria-label="`${t(choice.label)}: ${t('Browser')}`"
                                    class="inline-flex"
                                />
                            </td>
                            <td v-if="texts" class="py-2 text-center">
                                <UCheckbox
                                    v-model="form.choices[choice.key].sms"
                                    :aria-label="`${t(choice.label)}: ${t('Text message')}`"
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
                <p v-if="sms?.enabled && !texts" class="text-xs text-muted">
                    <ULink to="/admin/sms/phone" class="underline">{{
                        t('Add your phone number to get notices by text message too.')
                    }}</ULink>
                </p>
                <UButton type="submit" :label="t('Save')" :loading="form.processing" />
            </form>
        </UCard>

        <UCard class="lg:col-start-2">
            <template #header>
                <h2 class="font-semibold">{{ t('Chat') }}</h2>
            </template>

            <div class="space-y-3 text-sm">
                <p class="text-muted">
                    {{
                        t(
                            'Get the notices you tick under Chat in Slack, Microsoft Teams, Discord or any address that takes JSON: paste an incoming webhook address.',
                        )
                    }}
                </p>
                <div v-if="hook" class="flex items-center justify-between gap-2">
                    <p>
                        <span class="font-mono">{{ hook.host }}</span>
                        <span v-if="hook.last_status" class="text-muted">
                            · {{ t('Last answer: :status', { status: hook.last_status }) }}
                        </span>
                    </p>
                    <UModal
                        v-model:open="confirmingRemoval"
                        :title="t('Stop sending notices to chat?')"
                        :description="t('To start again, paste the webhook address from your chat app here.')"
                    >
                        <UButton :label="t('Remove')" size="sm" color="neutral" variant="outline" />
                        <template #footer>
                            <div class="flex w-full justify-end gap-2">
                                <UButton
                                    :label="t('Cancel')"
                                    color="neutral"
                                    variant="outline"
                                    @click="confirmingRemoval = false"
                                />
                                <UButton :label="t('Remove')" color="error" :loading="removing" @click="removeHook" />
                            </div>
                        </template>
                    </UModal>
                </div>
                <form class="flex items-start gap-2" @submit.prevent="saveHook">
                    <UFormField name="address" :error="hookForm.errors.address" class="flex-1">
                        <UInput
                            v-model="hookForm.address"
                            type="url"
                            class="w-full font-mono"
                            maxlength="2048"
                            :placeholder="hookPlaceholder"
                            :aria-label="t('Webhook address')"
                        />
                    </UFormField>
                    <UButton
                        type="submit"
                        :label="hook ? t('Replace') : t('Add')"
                        :loading="hookForm.processing"
                        :disabled="!hookForm.address"
                    />
                </form>
            </div>
        </UCard>
    </div>
</template>
