<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';

// Server side: modules/bookings/src/admin/bookings.rs. Times are on each service's own clock.
type Entry = {
    id: number;
    day: string;
    time: string;
    until: string;
    timeZone: string;
    service: string;
    name: string;
    email: string;
    notes: string;
    phone: string | null;
    status: 'confirmed' | 'pending' | 'cancelled';
};
const props = defineProps<{
    days: string[];
    today: string;
    previous: string | null;
    next: string | null;
    bookings: Entry[];
    pending: { count: number; first: string | null };
    services: { value: number; label: string }[];
    feed: string | null;
    texts: boolean;
}>();

const { t, locale } = useI18n();

const dayLabel = (date: string, options: Intl.DateTimeFormatOptions) =>
    new Intl.DateTimeFormat(locale.value, { ...options, timeZone: 'UTC' }).format(new Date(`${date}T00:00:00Z`));

const week = computed(() =>
    props.days.map((date) => ({
        date,
        label: dayLabel(date, { weekday: 'long', day: 'numeric', month: 'long' }),
        bookings: props.bookings.filter((booking) => booking.day === date),
    })),
);
const range = computed(() =>
    new Intl.DateTimeFormat(locale.value, { dateStyle: 'medium', timeZone: 'UTC' }).formatRange(
        new Date(`${props.days[0]}T00:00:00Z`),
        new Date(`${props.days[props.days.length - 1]}T00:00:00Z`),
    ),
);

const adding = ref(false);
const form = useForm({
    service_id: props.services[0]?.value ?? 0,
    date: props.today,
    time: '10:00',
    name: '',
    email: '',
    notes: '',
    phone: '',
    send_email: true,
});

function add(): void {
    form.post('/admin/bookings', {
        preserveScroll: true,
        onSuccess: () => {
            adding.value = false;
            form.reset('name', 'email', 'notes');
        },
    });
}

function confirm(booking: Entry): void {
    router.post(`/admin/bookings/${booking.id}/confirmation`, {}, { preserveScroll: true });
}

function cancel(booking: Entry): void {
    if (!window.confirm(t('Cancel the booking of :name? They get an email.', { name: booking.name }))) return;
    router.delete(`/admin/bookings/${booking.id}`, { preserveScroll: true });
}

const copied = ref(false);
async function copyFeed(): Promise<void> {
    if (!props.feed) return;
    await navigator.clipboard.writeText(props.feed);
    copied.value = true;
}

function renewFeed(): void {
    if (!window.confirm(t('Make a new address? Calendars subscribed to the old one stop getting bookings.'))) return;
    copied.value = false;
    router.post('/admin/bookings/feed-address', {}, { preserveScroll: true });
}
</script>

<template>
    <PageMeta :title="t('Bookings')" />

    <div class="mb-4 flex flex-wrap items-center justify-between gap-2">
        <div class="flex items-center gap-2">
            <UButton
                icon="i-lucide-chevron-left"
                color="neutral"
                variant="outline"
                :aria-label="t('Previous week')"
                :to="previous ? `/admin/bookings?week=${previous}` : undefined"
            />
            <h2 class="text-lg font-semibold">{{ range }}</h2>
            <UButton
                icon="i-lucide-chevron-right"
                color="neutral"
                variant="outline"
                :aria-label="t('Next week')"
                :to="next ? `/admin/bookings?week=${next}` : undefined"
            />
            <UButton :label="t('This week')" color="neutral" variant="ghost" to="/admin/bookings" />
        </div>
        <div class="flex gap-2">
            <UButton :label="t('Services')" color="neutral" variant="outline" to="/admin/bookings/services" />
            <UButton
                :label="t('Book by hand')"
                icon="i-lucide-plus"
                :disabled="!services.length"
                @click="adding = !adding"
            />
        </div>
    </div>

    <UAlert
        v-if="pending.count"
        class="mb-4"
        color="warning"
        variant="subtle"
        icon="i-lucide-clock"
        :title="t('Waiting for you to confirm: :count', { count: String(pending.count) })"
        :actions="
            pending.first && !days.includes(pending.first)
                ? [
                      {
                          label: t('Show the first'),
                          color: 'warning',
                          variant: 'outline',
                          to: `/admin/bookings?week=${pending.first}`,
                      },
                  ]
                : []
        "
    />

    <form
        v-if="adding"
        class="mb-6 grid max-w-3xl gap-4 rounded-lg border border-default p-4 sm:grid-cols-2"
        @submit.prevent="add"
    >
        <UFormField :label="t('Service')" name="service_id" required :error="form.errors.service_id">
            <USelect v-model="form.service_id" :items="services" class="w-full" />
        </UFormField>
        <div class="grid grid-cols-2 gap-2">
            <UFormField :label="t('Date')" name="date" required :error="form.errors.date">
                <UInput v-model="form.date" type="date" class="w-full" />
            </UFormField>
            <UFormField :label="t('Time')" name="time" required :error="form.errors.time">
                <UInput v-model="form.time" type="time" class="w-full" />
            </UFormField>
        </div>
        <UFormField :label="t('Name')" name="name" required :error="form.errors.name">
            <UInput v-model="form.name" class="w-full" maxlength="120" />
        </UFormField>
        <UFormField :label="t('Email')" name="email" required :error="form.errors.email">
            <UInput v-model="form.email" type="email" class="w-full" maxlength="255" />
        </UFormField>
        <UFormField
            v-if="texts"
            :label="t('Mobile number for a reminder by text')"
            name="phone"
            class="sm:col-span-2"
            :error="form.errors.phone"
        >
            <UInput
                v-model="form.phone"
                type="tel"
                class="w-full sm:w-72"
                maxlength="30"
                placeholder="+31 6 1234 5678"
            />
        </UFormField>
        <UFormField :label="t('Notes')" name="notes" class="sm:col-span-2" :error="form.errors.notes">
            <UTextarea v-model="form.notes" class="w-full" :rows="2" maxlength="1000" />
        </UFormField>
        <UCheckbox v-model="form.send_email" :label="t('Email them the booking')" class="sm:col-span-2" />
        <div class="flex gap-2 sm:col-span-2">
            <UButton type="submit" :label="t('Book')" :loading="form.processing" />
            <UButton :label="t('Cancel')" color="neutral" variant="ghost" @click="adding = false" />
        </div>
    </form>

    <div class="grid gap-3">
        <section
            v-for="day in week"
            :key="day.date"
            class="rounded-lg border border-default p-3"
            :class="{ 'border-primary': day.date === today }"
        >
            <h3 class="mb-2 font-medium">
                <time :datetime="day.date">{{ day.label }}</time>
            </h3>
            <p v-if="!day.bookings.length" class="text-sm text-muted">{{ t('No bookings.') }}</p>
            <ul class="grid gap-2">
                <li
                    v-for="booking in day.bookings"
                    :key="booking.id"
                    class="flex flex-wrap items-start justify-between gap-2 text-sm"
                    :class="{ 'opacity-60': booking.status === 'cancelled' }"
                >
                    <div>
                        <span class="font-mono" :class="{ 'line-through': booking.status === 'cancelled' }">
                            <time :datetime="`${booking.day}T${booking.time}`">{{ booking.time }}</time>–{{
                                booking.until
                            }}
                        </span>
                        <span class="ms-2 font-medium">{{ booking.service }}</span>
                        <span class="ms-2">{{ booking.name }}</span>
                        <ULink :to="`mailto:${booking.email}`" class="ms-2 text-muted">{{ booking.email }}</ULink>
                        <span v-if="booking.phone" class="ms-2 font-mono text-muted">{{ booking.phone }}</span>
                        <UBadge v-if="booking.status === 'pending'" color="warning" variant="subtle" class="ms-2">{{
                            t('To confirm')
                        }}</UBadge>
                        <UBadge v-if="booking.status === 'cancelled'" color="neutral" variant="subtle" class="ms-2">{{
                            t('Cancelled')
                        }}</UBadge>
                        <p v-if="booking.notes" class="mt-1 text-muted">{{ booking.notes }}</p>
                    </div>
                    <div v-if="booking.status !== 'cancelled'" class="flex gap-1">
                        <UButton
                            v-if="booking.status === 'pending'"
                            size="xs"
                            :label="t('Confirm')"
                            @click="confirm(booking)"
                        />
                        <UButton
                            size="xs"
                            color="neutral"
                            variant="ghost"
                            :label="t('Cancel')"
                            @click="cancel(booking)"
                        />
                    </div>
                </li>
            </ul>
        </section>
    </div>

    <section v-if="feed" class="mt-8 max-w-3xl text-sm">
        <h3 class="mb-1 font-medium">{{ t('In your calendar app') }}</h3>
        <p class="mb-2 text-muted">
            {{
                t(
                    'Subscribe to this private address to see the bookings in your calendar. Anyone with it can read them, so keep it to staff.',
                )
            }}
        </p>
        <div class="flex gap-2">
            <UInput :model-value="feed" readonly class="w-full font-mono" />
            <UButton :label="copied ? t('Copied') : t('Copy')" color="neutral" variant="outline" @click="copyFeed" />
        </div>
        <p class="mt-2 text-muted">
            {{ t('When someone who has it shouldn’t see bookings any more, make a new address.') }}
            <UButton :label="t('Make a new address')" color="neutral" variant="link" class="p-0" @click="renewFeed" />
        </p>
    </section>
</template>
