<script setup lang="ts">
// An opening-hours field on the site: whether it's open now and when that changes (worked out on
// the server in the site's time zone, modules/pages/src/support/opening_hours.rs), the week, and
// the coming dates that differ. Times are the site's, wherever the reader is.
import { computed } from 'vue';
import { DAYS, dayName } from '@modules/pages/resources/js/places';
import { formatDate, useI18n } from '@/shared/i18n';

type Span = [string, string];
export type ShownHours = {
    open: boolean;
    changes: string | null;
    today: string;
    week: Span[][];
    exceptions: Array<{ date: string; hours: Span[] }>;
};

const props = defineProps<{ hours: ShownHours }>();

const { t, locale } = useI18n();

const time = (clock: string) => formatDate(`2024-01-01T${clock}:00Z`, locale.value, { timeStyle: 'short' });
const spans = (list: Span[]) =>
    list.length ? list.map(([opens, closes]) => `${time(opens)}–${time(closes)}`).join(', ') : t('Closed');
const day = (date: string) =>
    formatDate(`${date}T00:00:00Z`, locale.value, { weekday: 'long', day: 'numeric', month: 'long' });

/** "Closes at 17:00", "Opens tomorrow at 09:00", "Opens Tuesday at 09:00". */
const change = computed(() => {
    const changes = props.hours.changes;
    if (!changes) return '';
    const [date, clock] = changes.split('T');
    const at = time(clock);
    const days = Math.round(
        (Date.parse(`${date}T00:00:00Z`) - Date.parse(`${props.hours.today}T00:00:00Z`)) / 86_400_000,
    );
    const weekday = formatDate(`${date}T00:00:00Z`, locale.value, { weekday: 'long' });
    if (props.hours.open) {
        if (days === 0) return t('Closes at :time', { time: at });
        if (days === 1) return t('Closes tomorrow at :time', { time: at });
        return t('Closes :day at :time', { day: weekday, time: at });
    }
    if (days === 0) return t('Opens at :time', { time: at });
    if (days === 1) return t('Opens tomorrow at :time', { time: at });
    return t('Opens :day at :time', { day: weekday, time: at });
});
</script>

<template>
    <div class="flex flex-col gap-4">
        <p class="font-medium">
            <span :class="hours.open ? 'text-green-700 dark:text-green-400' : 'text-muted-foreground'">{{
                hours.open ? t('Open now') : t('Closed now')
            }}</span>
            <span v-if="change" class="font-normal text-muted-foreground"> · {{ change }}</span>
        </p>
        <table class="w-full max-w-md text-sm">
            <tbody>
                <tr v-for="(list, index) in hours.week" :key="DAYS[index]" class="border-b last:border-0">
                    <th scope="row" class="py-1.5 pe-4 text-start font-medium">{{ dayName(index, locale) }}</th>
                    <td class="py-1.5">{{ spans(list) }}</td>
                </tr>
            </tbody>
        </table>
        <div v-if="hours.exceptions.length">
            <p class="mb-1 text-sm font-medium">{{ t('Dates that differ') }}</p>
            <ul class="text-sm">
                <li v-for="exception in hours.exceptions" :key="exception.date">
                    {{ day(exception.date) }}: {{ spans(exception.hours) }}
                </li>
            </ul>
        </div>
    </div>
</template>
