<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import ClientOnly from '@/shared/components/ClientOnly.vue';
import { onGoal, reach } from '@/shared/goals';
import LocalTime from '@/shared/components/LocalTime.vue';
import { realtimeEnabled, usePublicRealtime } from '@/shared/realtime';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { Badge } from '@/site/components/ui/badge';
import { Button } from '@/site/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/site/components/ui/card';

// The public site's features in one page (EXAMPLES_ENABLED). Server side: modules/examples/src/site.rs.
defineProps<{
    recent: { title: string; url: string; subtitle: string; featured: boolean }[];
    renderedAt: string;
    markdown: string;
    /** From the module's settings (Admin → Settings → Examples). */
    intro: string;
}>();

const page = usePage();

// Set only in the browser: on the server-rendered HTML it's still false.
const hydrated = ref(false);
const systemScheme = ref('');
onMounted(() => {
    hydrated.value = true;
    systemScheme.value = window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
});

// A public channel: anyone may listen, so only ever broadcast what anyone may read.
const announcements = ref<{ id: number; text: string }[]>([]);
let next = 0;
usePublicRealtime<{ text: string }>('announcements', 'ExampleAnnouncement', ({ text }) => {
    announcements.value = [{ id: next++, text }, ...announcements.value].slice(0, 10);
});
const live = realtimeEnabled();

// A global (Admin → Globals), shared with every site page; the demo seeder fills in `company`.
const globals = computed(
    () =>
        (page.props.modules.pages as { globals?: Record<string, Record<string, unknown>> } | undefined)?.globals ?? {},
);
const company = computed(() => globals.value.company as Record<string, string | undefined> | undefined);

// Goals this page hears, as analytics and experiments hear them (resources/js/shared/goals.ts).
const heard = ref<string[]>([]);
let stopGoals: VoidFunction | undefined;
onMounted(() => {
    stopGoals = onGoal((goal) => {
        heard.value = [goal, ...heard.value].slice(0, 5);
    });
});
onBeforeUnmount(() => stopGoals?.());
</script>

<template>
    <SiteLayout
        title="Examples"
        description="Server rendering, SEO tags, prefetching, local time, responsive images and live updates, each working on one page."
    >
        <h1 class="mb-2 text-3xl font-semibold tracking-tight">Examples</h1>
        <p v-if="intro" class="mb-4 max-w-2xl whitespace-pre-line">{{ intro }}</p>
        <p class="mb-10 max-w-2xl text-muted-foreground">
            Everything on this page is a working feature of the site. Each card says where its code lives.
        </p>

        <div class="grid gap-6 md:grid-cols-2">
            <Card>
                <CardHeader>
                    <CardTitle>Server rendering and hydration</CardTitle>
                    <CardDescription
                        >With <code>INERTIA_SSR=true</code> this page arrives as finished HTML.</CardDescription
                    >
                </CardHeader>
                <CardContent class="space-y-2 text-sm">
                    <p>Built by the server at <LocalTime :value="renderedAt" :options="{ timeStyle: 'medium' }" />.</p>
                    <p>
                        Vue in your browser:
                        <Badge :variant="hydrated ? 'default' : 'secondary'">{{
                            hydrated ? 'running' : 'not yet'
                        }}</Badge>
                    </p>
                    <p class="text-muted-foreground">
                        View the page source: the text is already there. The time first shows in UTC, then in your time
                        zone once the browser takes over (<code>LocalTime</code>, <code>ClientOnly</code>).
                    </p>
                    <p class="text-muted-foreground">
                        With <code>/examples</code> ticked under Admin → Settings → Response cache, visitors who aren't
                        signed in get the page from the cache: reload and the time stays put, until anything is saved
                        (<code>Module::cacheable_routes</code>).
                    </p>
                </CardContent>
            </Card>

            <Card>
                <CardHeader>
                    <CardTitle>SEO tags</CardTitle>
                    <CardDescription>
                        <code>&lt;SiteLayout title description&gt;</code> fills the head on the server.
                    </CardDescription>
                </CardHeader>
                <CardContent class="text-sm text-muted-foreground">
                    The server sets this page's <code>&lt;title&gt;</code> and description with
                    <code>head::merge</code> in its handler, so crawlers see them without JavaScript. Canonical URL,
                    Open Graph and Twitter tags come from <code>SeoHead.vue</code>, and
                    <code>&lt;html lang&gt;</code> follows the language switcher (now
                    <code>{{ page.props.locale }}</code>).
                </CardContent>
            </Card>

            <Card>
                <CardHeader>
                    <CardTitle>Prefetching links</CardTitle>
                    <CardDescription
                        ><code>&lt;Link prefetch&gt;</code> loads a page on hover, before the click.</CardDescription
                    >
                </CardHeader>
                <CardContent class="text-sm">
                    <ul v-if="recent.length" class="list-disc space-y-1 pl-5">
                        <li v-for="link in recent" :key="link.url">
                            <Link prefetch :href="link.url" class="underline underline-offset-4">{{ link.title }}</Link>
                            <span v-if="link.featured" aria-hidden="true"> ★</span>
                            <span v-if="link.subtitle" class="text-muted-foreground"> — {{ link.subtitle }}</span>
                        </li>
                    </ul>
                    <p v-else class="text-muted-foreground">Publish a page to get links here.</p>
                </CardContent>
            </Card>

            <Card>
                <CardHeader>
                    <CardTitle>Live announcements</CardTitle>
                    <CardDescription>
                        <code>usePublicRealtime</code> on the public <code>announcements</code> channel.
                    </CardDescription>
                </CardHeader>
                <CardContent class="text-sm">
                    <template v-if="live">
                        <ul v-if="announcements.length" class="space-y-1">
                            <li v-for="item in announcements" :key="item.id">📣 {{ item.text }}</li>
                        </ul>
                        <p v-else class="text-muted-foreground">
                            Waiting… Send one from the admin's Examples → Events page with “Send to the public site”.
                        </p>
                    </template>
                    <p v-else class="text-muted-foreground">
                        Live updates are off (no WebSocket server configured), so nothing arrives here.
                    </p>
                </CardContent>
            </Card>

            <Card class="md:col-span-2">
                <CardHeader>
                    <CardTitle>Globals</CardTitle>
                    <CardDescription>
                        Details the whole site shares, read from <code>page.props.modules.pages.globals</code> in any
                        template.
                    </CardDescription>
                </CardHeader>
                <CardContent class="text-sm">
                    <dl v-if="company" class="grid gap-x-4 gap-y-1 sm:grid-cols-[auto_1fr]">
                        <template v-if="company.phone">
                            <dt class="text-muted-foreground">Phone</dt>
                            <dd>{{ company.phone }}</dd>
                        </template>
                        <template v-if="company.hours">
                            <dt class="text-muted-foreground">Opening hours</dt>
                            <!-- Text, not v-html: only a Markdown field arrives as safe HTML, and this page
                                 can't tell which kind the global's field is. -->
                            <dd class="whitespace-pre-line">{{ company.hours }}</dd>
                        </template>
                    </dl>
                    <p class="mt-2 text-muted-foreground">
                        <template v-if="company"
                            >This is <code>modules.pages.globals.company</code>; edit it under Admin →
                            Globals.</template
                        >
                        <template v-else>
                            Define a global named <code>company</code> with a <code>phone</code> and a long text
                            <code>hours</code> field in Admin → Content model, fill it in under Admin → Globals, and it
                            shows here.
                        </template>
                    </p>
                </CardContent>
            </Card>

            <Card class="md:col-span-2">
                <CardHeader>
                    <CardTitle>Markdown and responsive images</CardTitle>
                    <CardDescription>
                        Rendered and sanitized on the server; media-library images get <code>srcset</code>,
                        <code>sizes</code>, dimensions and lazy loading.
                    </CardDescription>
                </CardHeader>
                <CardContent>
                    <!-- Sanitized by the server (ammonia) before it reaches v-html. -->
                    <div class="prose max-w-none dark:prose-invert" v-html="markdown" />
                </CardContent>
            </Card>

            <Card class="md:col-span-2">
                <CardHeader>
                    <CardTitle>Goals</CardTitle>
                    <CardDescription>
                        A click on anything with <code>data-goal</code> or on a link, and a <code>reach()</code> call,
                        as analytics counts them once Admin → System → Goals has a goal for the name.
                    </CardDescription>
                </CardHeader>
                <CardContent class="space-y-3 text-sm">
                    <div class="flex flex-wrap gap-2">
                        <Button data-goal="examples-button" variant="outline" size="sm"
                            >data-goal="examples-button"</Button
                        >
                        <Button variant="outline" size="sm" @click="reach('examples-reach')"
                            >reach('examples-reach')</Button
                        >
                    </div>
                    <p v-if="heard.length" class="text-muted-foreground">
                        Heard: <code v-for="goal in heard" :key="goal" class="mr-2">{{ goal }}</code>
                    </p>
                    <p v-else class="text-muted-foreground">Nothing heard yet.</p>
                </CardContent>
            </Card>

            <Card class="md:col-span-2">
                <CardHeader>
                    <CardTitle>Color mode and language</CardTitle>
                </CardHeader>
                <CardContent class="text-sm text-muted-foreground">
                    The theme button in the header switches system, light and dark before the first paint (no flash),
                    and the language switcher changes every string the site and server send.
                    <ClientOnly>
                        Your system prefers
                        <strong>{{ systemScheme }}</strong>.
                    </ClientOnly>
                </CardContent>
            </Card>
        </div>
    </SiteLayout>
</template>
