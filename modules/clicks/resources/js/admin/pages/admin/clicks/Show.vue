<script setup lang="ts">
import { computed } from 'vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import PageActions from '@/admin/components/PageActions.vue';
import LocalTime from '@/shared/components/LocalTime.vue';
import { useI18n } from '@/shared/i18n';
import type { ClickEvent } from '@/shared/types';

// Server side: modules/clicks/src/admin.rs. One visitor's pages and clicks on one day, in order,
// grouped by the page they were on.
const props = defineProps<{ day: string; visitor: string; events: ClickEvent[] }>();

const { t, locale } = useI18n();

const dayLabel = computed(() =>
    new Intl.DateTimeFormat(locale.value, { dateStyle: 'full', timeZone: 'UTC' }).format(
        new Date(`${props.day}T00:00:00Z`),
    ),
);

type Stop = { path: string; at: string; clicks: ClickEvent[] };

const stops = computed(() => {
    const list: Stop[] = [];
    for (const event of props.events) {
        const last = list[list.length - 1];
        if (event.kind === 'view' || !last || last.path !== event.path) {
            list.push({ path: event.path, at: event.created_at, clicks: [] });
        }
        if (event.kind === 'click') {
            list[list.length - 1].clicks.push(event);
        }
    }
    return list;
});

const clickCount = computed(() => props.events.filter((event) => event.kind === 'click').length);
</script>

<template>
    <PageMeta :title="t('Visitor :code', { code: visitor.slice(0, 6) })" />
    <PageActions>
        <UButton
            :to="`/admin/clicks?day=${day}`"
            :aria-label="t('All visitors')"
            icon="i-lucide-arrow-left"
            color="neutral"
            variant="outline"
        >
            <span class="max-sm:hidden">{{ t('All visitors') }}</span>
        </UButton>
    </PageActions>

    <p class="mb-6 text-sm text-muted">
        {{ dayLabel }} ·
        {{ t(':pages pages, :clicks clicks', { pages: String(stops.length), clicks: String(clickCount) }) }}
    </p>

    <ol class="relative ms-3 border-s border-default">
        <li v-for="(stop, index) in stops" :key="index" class="mb-6 ms-6">
            <span
                class="absolute -start-3 flex size-6 items-center justify-center rounded-full bg-primary/10 ring-4 ring-default"
            >
                <UIcon name="i-lucide-file-text" class="size-3.5 text-primary" />
            </span>
            <div class="flex flex-wrap items-baseline gap-x-3">
                <p class="font-mono text-sm font-medium break-all">{{ stop.path }}</p>
                <LocalTime :value="stop.at" :options="{ timeStyle: 'medium' }" class="text-xs text-muted" />
            </div>
            <ul v-if="stop.clicks.length" class="mt-2 space-y-1.5">
                <li
                    v-for="click in stop.clicks"
                    :key="click.id"
                    class="flex flex-wrap items-center gap-x-2 rounded-md bg-elevated/50 px-3 py-1.5 text-sm"
                >
                    <UIcon name="i-lucide-mouse-pointer-click" class="size-4 shrink-0 text-muted" />
                    <span class="font-medium">{{ click.label || t('Somewhere on the page') }}</span>
                    <span v-if="click.element" class="font-mono text-xs text-muted">{{ click.element }}</span>
                    <span v-if="click.target" class="font-mono text-xs text-muted break-all">→ {{ click.target }}</span>
                    <LocalTime
                        :value="click.created_at"
                        :options="{ timeStyle: 'medium' }"
                        class="ms-auto text-xs text-muted"
                    />
                </li>
            </ul>
        </li>
    </ol>
</template>
