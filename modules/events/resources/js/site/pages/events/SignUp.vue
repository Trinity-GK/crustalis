<script setup lang="ts">
import { Link, router } from '@inertiajs/vue3';
import { ref } from 'vue';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { Button } from '@/site/components/ui/button';
import { plainSpaces, useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import { startTime } from '../../when';

// The page an email's cancel link opens (modules/events/src/sign_ups.rs).
const props = defineProps<{
    token: string;
    event: { title: string; url: string; allDay: boolean; timeZone: string } | null;
    starts: string;
    waiting: boolean;
}>();

const { t, locale } = useI18n();
const cancelling = ref(false);

function date(): string {
    const zone = props.event?.timeZone ?? 'UTC';
    const text = plainSpaces(
        new Intl.DateTimeFormat(locale.value, { dateStyle: 'full', timeZone: zone }).format(new Date(props.starts)),
    );
    return props.event?.allDay ? text : `${text}, ${startTime(props.starts, zone, locale.value)}`;
}

function cancel(): void {
    cancelling.value = true;
    router.delete(route('events.sign_ups.destroy', { token: props.token }), {
        onFinish: () => (cancelling.value = false),
    });
}
</script>

<template>
    <SiteLayout :title="t('Your sign-up')">
        <h1 class="mb-6 text-3xl font-semibold tracking-tight">{{ t('Your sign-up') }}</h1>
        <div class="grid max-w-xl gap-4">
            <p v-if="event">
                <Link :href="event.url" class="font-medium underline-offset-4 hover:underline">{{ event.title }}</Link>
                <br />
                <time :datetime="starts">{{ date() }}</time>
            </p>
            <p>{{ waiting ? t('You’re on the waiting list for this date.') : t('You have a place on this date.') }}</p>
            <div>
                <Button variant="destructive" :disabled="cancelling" @click="cancel">{{
                    t('Cancel my sign-up')
                }}</Button>
            </div>
        </div>
    </SiteLayout>
</template>
