<script setup lang="ts">
// Switches browser notifications on or off for this browser, in the admin's top bar
// (modules/web_push/src/subscriptions.rs). Which notices come is chosen under Browser in
// Notifications; until then the browser shows what the bell does.
import { router, usePage } from '@inertiajs/vue3';
import { computed, onMounted, ref } from 'vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import { current, subscribe, supported } from '../push';

const page = usePage();
const { t } = useI18n();
const toast = useToast();
const key = computed(() => (page.props.modules.web_push as { key?: string } | undefined)?.key);
const stored = computed(() => `web-push:notices:${page.props.auth.user?.id ?? ''}`);
const available = ref(false);
const on = ref(false);
const busy = ref(false);

onMounted(async () => {
    available.value = supported();
    on.value = available.value && localStorage.getItem(stored.value) === '1' && (await current()) !== null;
});

async function switchOn(): Promise<void> {
    if (!key.value) return;
    busy.value = true;
    try {
        const subscription = await subscribe(key.value);
        if (!subscription) {
            busy.value = false;
            toast.add({
                title: t(`Your browser said no. You can allow notifications for this site in its settings.`),
                color: 'warning',
            });
            return;
        }
        router.post(
            route('web_push.subscriptions.store_mine'),
            { ...subscription },
            {
                preserveScroll: true,
                onSuccess: () => {
                    localStorage.setItem(stored.value, '1');
                    on.value = true;
                },
                onFinish: () => (busy.value = false),
            },
        );
    } catch {
        busy.value = false;
        toast.add({ title: t(`This browser can’t get notifications from this site.`), color: 'error' });
    }
}

async function switchOff(): Promise<void> {
    const subscription = await current();
    localStorage.removeItem(stored.value);
    on.value = false;
    if (!subscription) return;
    router.delete(route('web_push.subscriptions.destroy_mine'), {
        data: { endpoint: subscription.endpoint },
        preserveScroll: true,
    });
}
</script>

<template>
    <UTooltip
        v-if="key && available"
        :text="on ? t('Browser notifications are on here') : t('Get notifications in this browser')"
    >
        <UButton
            :icon="on ? 'i-lucide-bell-ring' : 'i-lucide-bell-plus'"
            color="neutral"
            variant="ghost"
            :loading="busy"
            :aria-pressed="on"
            :aria-label="t('Browser notifications')"
            @click="on ? switchOff() : switchOn()"
        />
    </UTooltip>
</template>
