<script setup lang="ts">
// Lists the next dates in each `upcoming-events` block (modules/events/src/pages.rs). Pages are
// built once for everyone, so the block holds only a link to /events and its dates come from
// /events.json, which changes as time passes. Renders nothing itself.
import { router } from '@inertiajs/vue3';
import { nextTick, onBeforeUnmount, onMounted } from 'vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { EventDate } from '@/shared/types';
import { when } from './when';

const { t, locale } = useI18n();

async function fill(block: HTMLElement): Promise<void> {
    block.dataset.eventsFilled = '1';
    const query = new URLSearchParams({
        tag: block.getAttribute('data-events-tag') ?? '',
        limit: block.getAttribute('data-events-limit') ?? '3',
    });
    try {
        const response = await fetch(`${route('events.site.upcoming')}?${query.toString()}`, {
            headers: { accept: 'application/json' },
        });
        if (!response.ok) return;
        const { dates } = (await response.json()) as { dates: EventDate[] };
        const list = document.createElement('ul');
        list.className = 'events-list';
        for (const date of dates) {
            const item = document.createElement('li');
            const link = document.createElement('a');
            link.href = date.url;
            link.textContent = date.title;
            const time = document.createElement('time');
            time.dateTime = date.starts;
            time.textContent = when(date, date.allDay, date.timeZone, locale.value);
            item.append(link, document.createElement('br'), time);
            list.append(item);
        }
        if (!dates.length) {
            const none = document.createElement('li');
            none.textContent = t('No events coming up.');
            list.append(none);
        }
        block.prepend(list);
    } catch {
        // The link to /events stays.
    }
}

function apply(): void {
    for (const block of document.querySelectorAll<HTMLElement>('.events-upcoming:not([data-events-filled])')) {
        void fill(block);
    }
}

let stop: VoidFunction | undefined;

onMounted(() => {
    apply();
    stop = router.on('navigate', () => void nextTick(apply));
});

onBeforeUnmount(() => stop?.());
</script>

<template>
    <span hidden />
</template>
