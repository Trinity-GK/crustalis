<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { computed, onMounted, ref } from 'vue';
import { useI18n } from '@/shared/i18n';

// A week of free times (from modules/bookings/src/site.rs `week_of`), grouped by day. The server
// draws them on the service's clock; once in the browser they move to the visitor's own time zone.
const props = defineProps<{
    week: { from: string; previous: string | null; next: string | null; slots: string[] };
    serviceZone: string;
    address: string;
}>();
const chosen = defineModel<string>({ required: true });

const { t, locale } = useI18n();
const zone = ref(props.serviceZone);
onMounted(() => {
    zone.value = Intl.DateTimeFormat().resolvedOptions().timeZone || props.serviceZone;
});

const days = computed(() => {
    const dayName = new Intl.DateTimeFormat(locale.value, { dateStyle: 'full', timeZone: zone.value });
    const key = new Intl.DateTimeFormat('en-CA', { timeZone: zone.value });
    const time = new Intl.DateTimeFormat(locale.value, { timeStyle: 'short', timeZone: zone.value });
    const groups = new Map<string, { date: string; label: string; slots: { at: string; label: string }[] }>();
    for (const at of props.week.slots) {
        const moment = new Date(at);
        const date = key.format(moment);
        if (!groups.has(date)) groups.set(date, { date, label: dayName.format(moment), slots: [] });
        groups.get(date)?.slots.push({ at, label: time.format(moment) });
    }
    return [...groups.values()];
});

function page(from: string): string {
    return `${props.address}?from=${from}`;
}
</script>

<template>
    <div class="grid gap-4">
        <nav class="flex items-center justify-between gap-2 text-sm" :aria-label="t('Weeks')">
            <Link
                v-if="week.previous"
                :href="page(week.previous)"
                preserve-scroll
                class="rounded-md border px-3 py-1.5 hover:bg-muted"
                >{{ t('Earlier') }}</Link
            >
            <span v-else />
            <Link
                v-if="week.next"
                :href="page(week.next)"
                preserve-scroll
                class="rounded-md border px-3 py-1.5 hover:bg-muted"
                >{{ t('Later') }}</Link
            >
        </nav>
        <p v-if="!days.length" class="text-muted-foreground">{{ t('No free times this week.') }}</p>
        <fieldset v-for="day in days" :key="day.date" class="grid gap-2">
            <legend class="mb-2 font-medium">
                <time :datetime="day.date">{{ day.label }}</time>
            </legend>
            <div class="flex flex-wrap gap-2">
                <label
                    v-for="slot in day.slots"
                    :key="slot.at"
                    class="cursor-pointer rounded-md border px-3 py-1.5 text-sm has-[:checked]:bg-primary has-[:checked]:text-primary-foreground has-[:focus-visible]:ring-2 has-[:focus-visible]:ring-ring"
                >
                    <input v-model="chosen" type="radio" name="slot" :value="slot.at" class="sr-only" />
                    <time :datetime="slot.at">{{ slot.label }}</time>
                </label>
            </div>
        </fieldset>
        <p class="text-xs text-muted-foreground">
            {{ t('Times are in :zone.', { zone: zone.replaceAll('_', ' ') }) }}
        </p>
    </div>
</template>
