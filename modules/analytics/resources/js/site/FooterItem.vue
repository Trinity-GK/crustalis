<script setup lang="ts">
// Reports goals the visitor reaches and the page's Core Web Vitals (modules/analytics/src/site),
// while views are counted. Both go with `sendBeacon`, carry no cookie of their own and nothing
// about the visitor; the server leaves out bots and staff. Renders nothing itself.
import { router, usePage } from '@inertiajs/vue3';
import { onBeforeUnmount, onMounted } from 'vue';
import { matches, onGoal } from '@/shared/goals';
import { route } from '@/shared/routes';
import type { AnalyticsReportedGoal } from '@/shared/types';

const page = usePage();

type State = { goals: AnalyticsReportedGoal[]; vitals: boolean };

function state(): State | undefined {
    return page.props.modules.analytics as State | undefined;
}

function send(url: string, body: unknown): void {
    const blob = new Blob([JSON.stringify(body)], { type: 'application/json' });
    if (!navigator.sendBeacon?.(url, blob)) {
        void fetch(url, { method: 'POST', body: blob, keepalive: true }).catch(() => undefined);
    }
}

// Each goal counts once per page a visitor sees.
let reached = new Set<number>();

function goal(event: string): void {
    for (const known of state()?.goals ?? []) {
        if (!reached.has(known.id) && matches(known.event, event)) {
            reached.add(known.id);
            send(route('analytics.site.goals.store'), { goal: known.id });
        }
    }
}

// LCP is measured for the page the visitor opened; INP and CLS go on across Inertia visits and
// count for that page too.
async function measure(): Promise<void> {
    const path = location.pathname;
    const measured = new Map<string, number>();
    const flush = () => {
        if (measured.size > 0) {
            const metrics = [...measured].map(([name, value]) => ({ name, value }));
            measured.clear();
            send(route('analytics.site.vitals.store'), { path, metrics });
        }
    };

    const { onCLS, onINP, onLCP } = await import('web-vitals');
    for (const on of [onCLS, onINP, onLCP]) {
        on((metric) => {
            measured.set(metric.name, metric.value);
        });
    }
    // After web-vitals' own listeners, which report on the same event.
    document.addEventListener('visibilitychange', () => {
        if (document.visibilityState === 'hidden') {
            queueMicrotask(flush);
        }
    });
}

let stopGoals: VoidFunction | undefined;
let stopNavigate: VoidFunction | undefined;

onMounted(() => {
    if (!state()) {
        return;
    }
    stopGoals = onGoal(goal);
    stopNavigate = router.on('navigate', () => {
        reached = new Set();
    });
    if (state()?.vitals) {
        void measure().catch(() => undefined);
    }
});

onBeforeUnmount(() => {
    stopGoals?.();
    stopNavigate?.();
});
</script>

<template>
    <span hidden />
</template>
