<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import { computed, onMounted, ref } from 'vue';
import InputError from '@/site/components/InputError.vue';
import { Button } from '@/site/components/ui/button';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { useI18n } from '@/shared/i18n';
import SlotPicker from '../../SlotPicker.vue';

// Server side: modules/bookings/src/manage.rs. Reached from the link in every booking email.
const props = defineProps<{
    token: string;
    service: { name: string; slug: string; timeZone: string };
    booking: {
        starts: string;
        ends: string;
        name: string;
        status: 'confirmed' | 'pending' | 'cancelled';
        upcoming: boolean;
    };
    week: { from: string; previous: string | null; next: string | null; slots: string[] } | null;
}>();

const { t, locale } = useI18n();
const zone = ref(props.service.timeZone);
onMounted(() => {
    zone.value = Intl.DateTimeFormat().resolvedOptions().timeZone || props.service.timeZone;
});

const when = computed(() =>
    new Intl.DateTimeFormat(locale.value, { dateStyle: 'full', timeStyle: 'short', timeZone: zone.value }).format(
        new Date(props.booking.starts),
    ),
);
const status = computed(
    () =>
        ({
            confirmed: t('Confirmed'),
            pending: t('Waiting for us to confirm'),
            cancelled: t('Cancelled'),
        })[props.booking.status],
);

const address = `/bookings/manage/${props.token}`;
// Its own time is free to it, but moving there changes nothing.
const otherTimes = computed(() =>
    props.week ? { ...props.week, slots: props.week.slots.filter((at) => at !== props.booking.starts) } : null,
);
const moving = useForm({ starts: '' });
const cancelling = ref(false);

function move(): void {
    moving.put(address, { preserveScroll: 'errors', onSuccess: () => moving.reset() });
}

function cancel(): void {
    if (!window.confirm(t('Cancel this booking?'))) return;
    cancelling.value = true;
    router.delete(address, { onFinish: () => (cancelling.value = false) });
}
</script>

<template>
    <SiteLayout :title="t('Your booking')">
        <h1 class="text-3xl font-semibold tracking-tight">{{ t('Your booking') }}</h1>
        <dl class="mt-6 grid max-w-xl grid-cols-[auto_1fr] gap-x-6 gap-y-2 rounded-lg border p-5">
            <dt class="text-muted-foreground">{{ t('What') }}</dt>
            <dd>{{ service.name }}</dd>
            <dt class="text-muted-foreground">{{ t('When') }}</dt>
            <dd>
                <time :datetime="booking.starts" :class="{ 'line-through': booking.status === 'cancelled' }">{{
                    when
                }}</time>
                <span class="block text-xs text-muted-foreground">{{ zone.replaceAll('_', ' ') }}</span>
            </dd>
            <dt class="text-muted-foreground">{{ t('Name') }}</dt>
            <dd>{{ booking.name }}</dd>
            <dt class="text-muted-foreground">{{ t('Status') }}</dt>
            <dd>{{ status }}</dd>
        </dl>

        <form v-if="otherTimes" class="mt-10 grid max-w-2xl gap-4" @submit.prevent="move">
            <h2 class="text-xl font-semibold">{{ t('Move to another time') }}</h2>
            <SlotPicker
                v-model="moving.starts"
                :week="otherTimes"
                :service-zone="service.timeZone"
                :address="address"
            />
            <InputError :message="moving.errors.starts" />
            <div>
                <Button type="submit" :disabled="moving.processing || !moving.starts">{{ t('Move') }}</Button>
            </div>
        </form>

        <section v-if="booking.upcoming" class="mt-10 max-w-2xl">
            <h2 class="mb-2 text-xl font-semibold">{{ t('Can’t come?') }}</h2>
            <Button variant="outline" :disabled="cancelling" @click="cancel">{{ t('Cancel booking') }}</Button>
        </section>
    </SiteLayout>
</template>
