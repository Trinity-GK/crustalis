<script setup lang="ts">
// The content calendar: scheduled and published pages and entries by day, in a month or week view.
// Dragging a scheduled item to another day keeps its time of day and moves it there.
import { router } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import type { CalendarItem, CalendarType } from '@/shared/types';
import LocalTime from '@/shared/components/LocalTime.vue';

const props = defineProps<{
    items: CalendarItem[];
    recent: CalendarItem[];
    types: CalendarType[];
    filters: { type: string; from: string | null; view: string };
}>();

const { t, locale } = useI18n();

type View = 'month' | 'week';
const view = ref<View>(props.filters.view === 'week' ? 'week' : 'month');
const type = ref(props.filters.type || 'all');

function startOfDay(date: Date): Date {
    return new Date(date.getFullYear(), date.getMonth(), date.getDate());
}
function addDays(date: Date, days: number): Date {
    return new Date(date.getFullYear(), date.getMonth(), date.getDate() + days);
}
/** Weeks start on Monday. */
function startOfWeek(date: Date): Date {
    return addDays(startOfDay(date), -((date.getDay() + 6) % 7));
}
/** The local day as YYYY-MM-DD, which a <time> element's datetime also takes. */
// Days, weeks and times are the browser's own, as the editor schedules them: the admin isn't
// server-rendered, so there's no reason to show UTC here.
function local(date: Date, options: Intl.DateTimeFormatOptions): string {
    return new Intl.DateTimeFormat(locale.value, options).format(date);
}

function dayKey(date: Date): string {
    const pad = (part: number) => String(part).padStart(2, '0');
    return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

// The month view's anchor is the 1st; the week view's is a Monday.
function anchorFor(date: Date, mode: View): Date {
    return mode === 'month' ? new Date(date.getFullYear(), date.getMonth(), 1) : startOfWeek(date);
}
const anchor = ref(anchorFor(props.filters.from ? addDays(new Date(props.filters.from), 7) : new Date(), view.value));

const days = computed<Date[]>(() => {
    if (view.value === 'week') return Array.from({ length: 7 }, (_, i) => addDays(anchor.value, i));
    const first = startOfWeek(anchor.value);
    const last = new Date(anchor.value.getFullYear(), anchor.value.getMonth() + 1, 0);
    const count = Math.ceil(((last.getTime() - first.getTime()) / 86_400_000 + 1) / 7) * 7;
    return Array.from({ length: count }, (_, i) => addDays(first, i));
});

const byDay = computed(() => {
    const map = new Map<string, CalendarItem[]>();
    for (const item of props.items) {
        const key = dayKey(new Date(item.publishedAt));
        map.set(key, [...(map.get(key) ?? []), item]);
    }
    return map;
});

const heading = computed(() =>
    view.value === 'month'
        ? local(anchor.value, { year: 'numeric', month: 'long' })
        : `${local(anchor.value, { dateStyle: 'medium' })} – ${local(addDays(anchor.value, 6), { dateStyle: 'medium' })}`,
);
const weekdays = computed(() => days.value.slice(0, 7).map((day) => local(day, { weekday: 'short' })));
const typeOptions = computed(() => [
    { label: t('All types'), value: 'all' },
    ...props.types.map((kind) => ({ label: t(kind.plural), value: kind.key })),
]);
const views = computed(() => [
    { label: t('Month'), value: 'month' },
    { label: t('Week'), value: 'week' },
]);

function load(): void {
    const from = days.value[0]!;
    const to = addDays(days.value[days.value.length - 1]!, 1);
    router.get(
        '/admin/calendar',
        {
            from: from.toISOString(),
            to: to.toISOString(),
            type: type.value === 'all' ? undefined : type.value,
            view: view.value,
        },
        { preserveState: true, preserveScroll: true, replace: true },
    );
}

function move(step: number): void {
    anchor.value =
        view.value === 'month'
            ? new Date(anchor.value.getFullYear(), anchor.value.getMonth() + step, 1)
            : addDays(anchor.value, 7 * step);
    load();
}
function today(): void {
    anchor.value = anchorFor(new Date(), view.value);
    load();
}
function changeView(mode: View): void {
    view.value = mode;
    anchor.value = anchorFor(anchor.value, mode);
    load();
}

const dragged = ref<CalendarItem | null>(null);
const now = new Date();

function drop(day: Date): void {
    const item = dragged.value;
    dragged.value = null;
    if (!item?.canReschedule) return;

    const was = new Date(item.publishedAt);
    const next = new Date(day.getFullYear(), day.getMonth(), day.getDate(), was.getHours(), was.getMinutes());
    if (dayKey(next) === dayKey(was)) return;

    router.put(
        `/admin/calendar/${item.id}`,
        { published_at: next.toISOString() },
        { preserveScroll: true, preserveState: true },
    );
}

function when(item: CalendarItem): string {
    return local(new Date(item.publishedAt), { dateStyle: 'medium', timeStyle: 'short' });
}
function typeName(key: string): string {
    return t(props.types.find((kind) => kind.key === key)?.plural ?? key);
}
</script>

<template>
    <PageMeta :title="t('Calendar')" />

    <div class="mb-4 flex flex-wrap items-center gap-2">
        <UButton
            icon="i-lucide-chevron-left"
            color="neutral"
            variant="outline"
            :aria-label="t('Previous')"
            @click="move(-1)"
        />
        <UButton :label="t('Today')" color="neutral" variant="outline" @click="today" />
        <UButton
            icon="i-lucide-chevron-right"
            color="neutral"
            variant="outline"
            :aria-label="t('Next')"
            @click="move(1)"
        />
        <h2 class="mx-2 text-lg font-semibold text-highlighted">{{ heading }}</h2>
        <div class="ms-auto flex gap-2">
            <USelect v-model="type" :items="typeOptions" class="w-40" @update:model-value="load" />
            <USelect
                :model-value="view"
                :items="views"
                class="w-32"
                @update:model-value="(mode) => changeView(mode as View)"
            />
        </div>
    </div>

    <p class="mb-2 text-sm text-muted">
        {{ t('Drag a scheduled item to another day to move it. Published items stay where they are.') }}
    </p>

    <div class="grid grid-cols-7 overflow-hidden rounded-lg border border-default text-sm">
        <div
            v-for="weekday in weekdays"
            :key="weekday"
            class="border-b border-default bg-elevated px-2 py-1 text-xs font-medium text-muted"
        >
            {{ weekday }}
        </div>
        <div
            v-for="day in days"
            :key="dayKey(day)"
            class="min-h-28 border-b border-s border-default p-1.5"
            :class="[
                view === 'month' && day.getMonth() !== anchor.getMonth() ? 'bg-muted/40' : '',
                dayKey(day) === dayKey(now) ? 'ring-2 ring-primary ring-inset' : '',
                view === 'week' ? 'min-h-64' : '',
            ]"
            :data-day="dayKey(day)"
            @dragover.prevent
            @drop.prevent="drop(day)"
        >
            <p class="mb-1 text-xs text-muted">
                <time :datetime="dayKey(day)">{{ day.getDate() }}</time>
            </p>
            <a
                v-for="item in byDay.get(dayKey(day)) ?? []"
                :key="item.id"
                :href="item.editUrl"
                :draggable="item.canReschedule"
                class="mb-1 block truncate rounded px-1.5 py-0.5 text-xs"
                :class="
                    item.scheduled
                        ? 'bg-primary/15 text-primary hover:bg-primary/25'
                        : 'bg-elevated text-default hover:bg-accented'
                "
                :title="`${item.title} · ${typeName(item.contentType)} · ${when(item)}`"
                @click.prevent="router.visit(item.editUrl)"
                @dragstart="dragged = item"
            >
                <LocalTime :value="item.publishedAt" :options="{ timeStyle: 'short' }" class="tabular-nums" />
                {{ item.title }}
            </a>
        </div>
    </div>

    <UCard class="mt-8 max-w-3xl">
        <template #header>
            <p class="font-medium text-highlighted">{{ t('Recently published') }}</p>
        </template>
        <p v-if="recent.length === 0" class="text-sm text-muted">{{ t('Nothing published yet.') }}</p>
        <ul class="divide-y divide-default text-sm">
            <li v-for="item in recent" :key="item.id" class="flex items-center justify-between gap-3 py-2">
                <ULink :to="item.editUrl" class="font-medium text-highlighted">{{ item.title }}</ULink>
                <span class="text-muted">
                    {{ typeName(item.contentType) }} ·
                    <LocalTime :value="item.publishedAt" :options="{ dateStyle: 'medium', timeStyle: 'short' }" />
                </span>
            </li>
        </ul>
    </UCard>
</template>
