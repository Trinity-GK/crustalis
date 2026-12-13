<script setup lang="ts">
// Shows each `flag` block while its flag is on and one version of each `experiment` block
// (modules/feature_flags/src/blocks.rs), and reports views and conversions for visitors who count:
// signed in, or agreed to analytics. Each experiment's version comes from the visitor's number,
// which the server draws the same way every time. A goal is a page reached, or a click or form
// sent as resources/js/shared/goals.ts reports them. The browser remembers what it reported, so a
// visitor counts once. Renders nothing itself.
import { router, useHttp, usePage } from '@inertiajs/vue3';
import { nextTick, onBeforeUnmount, onMounted } from 'vue';
import { matches, onGoal } from '@/shared/goals';
import { route } from '@/shared/routes';
import type { SiteFlags } from '@/shared/types';

const page = usePage();
const KEY = 'data-feature_flags-key';

const view = useHttp<{ experiment: string; versions: number }, { counted: boolean }>(
    'post',
    route('feature_flags.site.views.store'),
    { experiment: '', versions: 2 },
);
const conversion = useHttp<{ experiment: string }, { counted: boolean }>(
    'post',
    route('feature_flags.site.conversions.store'),
    { experiment: '' },
);

function remembered(name: string): boolean {
    try {
        return localStorage.getItem(`feature_flags:${name}`) !== null;
    } catch {
        return true;
    }
}

function remember(name: string): void {
    try {
        localStorage.setItem(`feature_flags:${name}`, '1');
    } catch {
        // Storage is off: nothing is counted twice, since `remembered` says yes.
    }
}

function apply(): void {
    const state = page.props.modules.feature_flags as SiteFlags | undefined;
    if (!state) {
        return;
    }

    for (const block of document.querySelectorAll<HTMLElement>('.feature_flags-flag')) {
        block.classList.toggle('feature_flags-on', state.flags[block.getAttribute(KEY) ?? ''] === true);
    }

    for (const block of document.querySelectorAll<HTMLElement>('.feature_flags-experiment')) {
        const key = block.getAttribute(KEY) ?? '';
        const experiment = state.experiments[key];
        const versions = block.querySelectorAll<HTMLElement>(':scope > .feature_flags-version');
        if (!experiment || versions.length < 2) {
            continue;
        }
        const chosen = experiment.winner ?? (experiment.bucket === null ? 0 : experiment.bucket % versions.length);
        block.classList.add('feature_flags-chosen');
        versions.forEach((version, index) => version.classList.toggle('feature_flags-shown', index === chosen));

        if (experiment.bucket !== null && experiment.winner === null && !remembered(`seen:${key}`)) {
            remember(`seen:${key}`);
            view.experiment = key;
            view.versions = versions.length;
            void view.submit().catch(() => undefined);
        }
    }

    convert((goal) => goal === location.pathname);
}

/** Reports a conversion for each running experiment whose goal `reached` says was met. */
function convert(reached: (goal: string) => boolean): void {
    const state = page.props.modules.feature_flags as SiteFlags | undefined;
    for (const [key, experiment] of Object.entries(state?.experiments ?? {})) {
        const counts =
            experiment.bucket !== null &&
            experiment.winner === null &&
            reached(experiment.goal) &&
            remembered(`seen:${key}`) &&
            !remembered(`converted:${key}`);
        if (counts) {
            remember(`converted:${key}`);
            conversion.experiment = key;
            void conversion.submit().catch(() => undefined);
        }
    }
}

// A path goal is reached by visiting the page, not by clicking a link to it.
function goal(event: string): void {
    convert((goal) => !goal.startsWith('/') && matches(goal, event));
}

let stop: VoidFunction | undefined;
let stopGoals: VoidFunction | undefined;

onMounted(() => {
    apply();
    stop = router.on('navigate', () => void nextTick(apply));
    stopGoals = onGoal(goal);
});

onBeforeUnmount(() => {
    stop?.();
    stopGoals?.();
});
</script>

<template>
    <span hidden />
</template>
