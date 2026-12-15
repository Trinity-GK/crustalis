<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import { computed } from 'vue';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { plainSpaces, useI18n } from '@/shared/i18n';
import type { EventDate, EventDay, PageTag } from '@/shared/types';
import { badge, day, startTime, when } from '../../when';

// Server side: modules/events/src/site.rs. Each event's times are in its own time zone.
const props = defineProps<{
    title: string;
    view: 'list' | 'month' | 'week';
    feed: string;
    tag: PageTag | null;
    upcoming?: EventDate[];
    past?: EventDate[];
    days?: EventDay[];
    period?: string;
    previous?: string;
    next?: string;
    today?: string;
}>();

const { t, locale } = useI18n();

const tagSlug = computed(() => props.tag?.url.split('/').pop() ?? '');

function address(view: string, at?: string): string {
    const query = new URLSearchParams();
    if (view !== 'list') query.set('view', view);
    if (at) query.set('at', at);
    if (tagSlug.value) query.set('tag', tagSlug.value);
    const text = query.toString();
    return text ? `/events?${text}` : '/events';
}

const views = computed(() => [
    { key: 'list', label: t('List') },
    { key: 'month', label: t('Month') },
    { key: 'week', label: t('Week') },
]);

const heading = computed(() => {
    if (!props.period) return '';
    if (props.view === 'month') return day(`${props.period}-01`, locale.value, { month: 'long', year: 'numeric' });
    const days = props.days ?? [];
    const first = days[0]?.date ?? props.period;
    const last = days[days.length - 1]?.date ?? props.period;
    return plainSpaces(
        new Intl.DateTimeFormat(locale.value, { dateStyle: 'medium', timeZone: 'UTC' }).formatRange(
            new Date(`${first}T00:00:00Z`),
            new Date(`${last}T00:00:00Z`),
        ),
    );
});

// Monday to Sunday, from a known Monday.
const weekdays = computed(() =>
    [4, 5, 6, 7, 8, 9, 10].map((date) =>
        day(`2027-01-${String(date).padStart(2, '0')}`, locale.value, { weekday: 'short' }),
    ),
);

// Calendar apps subscribe to `webcal://`: built from the site's address the server shares, not from
// the browser's location, so the server renders the same link the browser does.
const page = usePage();
const webcal = computed(() => {
    const site = page.props.links.site.replace(/\/$/, '');
    return /^https?:\/\//.test(site) ? `${site.replace(/^https?:/, 'webcal:')}${props.feed}` : props.feed;
});

function repeats(date: EventDate): string {
    if (date.repeats === 'weekly') return t('Every week');
    if (date.repeats === 'monthly') return t('Every month');
    return '';
}
</script>

<template>
    <SiteLayout :title="title">
        <div class="mb-8 flex flex-wrap items-end justify-between gap-4">
            <div>
                <h1 class="text-3xl font-semibold tracking-tight">{{ title }}</h1>
                <p v-if="tag" class="mt-2 text-sm text-muted-foreground">
                    <Link :href="address(view)" class="underline underline-offset-4">{{ t('Show all events') }}</Link>
                </p>
            </div>
            <nav class="flex flex-wrap items-center gap-2 text-sm" :aria-label="t('How to show events')">
                <Link
                    v-for="option in views"
                    :key="option.key"
                    :href="address(option.key)"
                    class="rounded-md border px-3 py-1.5"
                    :class="option.key === view ? 'bg-primary text-primary-foreground' : 'hover:bg-muted'"
                    :aria-current="option.key === view ? 'page' : undefined"
                    >{{ option.label }}</Link
                >
                <a :href="webcal" class="rounded-md border px-3 py-1.5 hover:bg-muted">{{ t('Subscribe') }}</a>
            </nav>
        </div>

        <template v-if="view === 'list'">
            <p v-if="!upcoming?.length" class="text-muted-foreground">{{ t('No events coming up.') }}</p>
            <ul class="grid gap-4">
                <li v-for="date in upcoming" :key="date.id" class="flex gap-4 rounded-lg border p-4">
                    <time
                        :datetime="date.starts"
                        class="flex w-16 shrink-0 flex-col items-center justify-center rounded-md bg-muted py-2"
                    >
                        <span class="text-2xl font-semibold leading-none">{{
                            badge(date.starts, date.timeZone, locale).day
                        }}</span>
                        <span class="text-xs uppercase text-muted-foreground">{{
                            badge(date.starts, date.timeZone, locale).month
                        }}</span>
                    </time>
                    <div class="min-w-0">
                        <h2 class="text-lg font-semibold">
                            <Link :href="date.url" class="hover:underline">{{ date.title }}</Link>
                        </h2>
                        <p class="text-sm">{{ when(date, date.allDay, date.timeZone, locale) }}</p>
                        <p class="text-sm text-muted-foreground">
                            {{
                                [date.place, date.online ? t('Online') : '', repeats(date)].filter(Boolean).join(' · ')
                            }}
                        </p>
                        <p v-if="date.excerpt" class="mt-2 text-sm">{{ date.excerpt }}</p>
                    </div>
                </li>
            </ul>

            <template v-if="past?.length">
                <h2 class="mb-4 mt-12 text-xl font-semibold">{{ t('Past events') }}</h2>
                <ul class="grid gap-2 text-sm text-muted-foreground">
                    <li v-for="date in past" :key="date.id">
                        <Link :href="date.url" class="font-medium text-foreground hover:underline">{{
                            date.title
                        }}</Link>
                        · {{ when(date, date.allDay, date.timeZone, locale) }}
                    </li>
                </ul>
            </template>
        </template>

        <template v-else>
            <div class="mb-4 flex flex-wrap items-center justify-between gap-2">
                <h2 class="text-xl font-semibold">{{ heading }}</h2>
                <div class="flex gap-2 text-sm">
                    <Link :href="address(view, previous)" class="rounded-md border px-3 py-1.5 hover:bg-muted">{{
                        t('Previous')
                    }}</Link>
                    <Link :href="address(view, today)" class="rounded-md border px-3 py-1.5 hover:bg-muted">{{
                        t('Today')
                    }}</Link>
                    <Link :href="address(view, next)" class="rounded-md border px-3 py-1.5 hover:bg-muted">{{
                        t('Next')
                    }}</Link>
                </div>
            </div>
            <div class="grid gap-px overflow-hidden rounded-lg border bg-border sm:grid-cols-7">
                <div
                    v-for="name in weekdays"
                    :key="name"
                    class="hidden bg-muted px-2 py-1 text-center text-xs font-medium sm:block"
                    aria-hidden="true"
                >
                    {{ name }}
                </div>
                <div
                    v-for="cell in days"
                    :key="cell.date"
                    class="bg-background p-2 sm:min-h-24"
                    :class="[cell.inside ? '' : 'text-muted-foreground', cell.dates.length ? '' : 'hidden sm:block']"
                >
                    <time
                        :datetime="cell.date"
                        class="text-sm"
                        :class="cell.today ? 'rounded-full bg-primary px-1.5 text-primary-foreground' : ''"
                    >
                        <span class="sm:hidden">{{
                            day(cell.date, locale, { weekday: 'long', day: 'numeric', month: 'long' })
                        }}</span>
                        <span class="hidden sm:inline">{{ day(cell.date, locale, { day: 'numeric' }) }}</span>
                    </time>
                    <ul class="mt-1 grid gap-1">
                        <li v-for="date in cell.dates" :key="`${date.id}-${date.starts}`" class="text-xs">
                            <Link
                                :href="date.url"
                                class="block truncate rounded bg-primary/10 px-1 py-0.5 hover:bg-primary/20"
                            >
                                <span v-if="!date.allDay" class="font-medium">{{
                                    startTime(date.starts, date.timeZone, locale)
                                }}</span>
                                {{ date.title }}
                            </Link>
                        </li>
                    </ul>
                </div>
            </div>
        </template>
    </SiteLayout>
</template>
