<script setup lang="ts">
import { Link, router } from '@inertiajs/vue3';
import { ref } from 'vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useSiteUrl } from '@/admin/lib/site';
import { route } from '@/shared/routes';

// One working demo per feature (EXAMPLES_ENABLED). Each page lists the files it's made of.
const siteUrl = useSiteUrl();

// modules/examples/src/admin/notices.rs: a notice to yourself, delivered as your choices on
// Admin → Notifications say.
const sending = ref(false);

function sendNotice(): void {
    router.post(
        route('examples.admin.notices.store'),
        {},
        { preserveScroll: true, onStart: () => (sending.value = true), onFinish: () => (sending.value = false) },
    );
}

const examples = [
    {
        title: 'Live props',
        icon: 'i-lucide-refresh-cw',
        href: route('examples.admin.clicks.index'),
        description:
            'A prop that reloads itself on every open copy of the page when an event is broadcast. No WebSocket code in Vue.',
    },
    {
        title: 'Events and connection status',
        icon: 'i-lucide-radio',
        href: route('examples.admin.messages.index'),
        description:
            'useRealtime on a private channel, to_others(), a public broadcast to the site, and useConnectionStatus.',
    },
    {
        title: 'Chat',
        icon: 'i-lucide-messages-square',
        href: route('examples.admin.chat.index'),
        description: 'A staff chat room: history, live messages, who is online and who is typing (whispers).',
    },
    {
        title: 'Presence',
        icon: 'i-lucide-users',
        href: route('examples.admin.show', { example: 'presence' }),
        description: 'usePresence: who else has this page open, as a reactive list.',
    },
    {
        title: 'Forms with live validation',
        icon: 'i-lucide-list-checks',
        href: route('examples.admin.signups.create'),
        description: 'Precognition: one set of Rust rules checks each field as it loses focus, and again on submit.',
    },
    {
        title: 'Typed requests',
        icon: 'i-lucide-arrow-left-right',
        href: route('examples.admin.show', { example: 'http' }),
        description: 'useHttp with request and response types generated from Rust structs, and typed route names.',
    },
    {
        title: 'Content modelling',
        icon: 'i-lucide-chef-hat',
        href: route('examples.admin.show', { example: 'content' }),
        description:
            'A content type with every field kind, translations and revisions, page fields, a content check, a block and an AI tool.',
    },
    {
        title: 'Email templates',
        icon: 'i-lucide-mail',
        href: route('examples.admin.show', { example: 'email' }),
        description:
            'MJML templates with the site’s email style, a live preview and versions, and how a module sends one.',
    },
    {
        title: 'Interface building blocks',
        icon: 'i-lucide-layout-template',
        href: route('examples.admin.show', { example: 'interface' }),
        description:
            'PageMeta and PageActions, persistent layouts, ClientOnly, LocalTime, translations and typed routes.',
    },
];
</script>

<template>
    <PageMeta title="Examples" />
    <div class="grid max-w-5xl gap-4 sm:grid-cols-2 lg:grid-cols-3">
        <Link v-for="example in examples" :key="example.href" :href="example.href" class="block">
            <UCard class="h-full transition hover:ring-primary">
                <div class="mb-2 flex items-center gap-2 font-medium">
                    <UIcon :name="example.icon" class="size-5 text-primary" />
                    {{ example.title }}
                </div>
                <p class="text-sm text-muted">{{ example.description }}</p>
            </UCard>
        </Link>
        <UCard class="h-full">
            <div class="mb-2 flex items-center gap-2 font-medium">
                <UIcon name="i-lucide-bell" class="size-5 text-primary" />
                Notices
            </div>
            <p class="text-sm text-muted">
                A module declares a kind of notice and sends it with notices::send; each reader gets it in the bell, by
                email, in chat or in their browser, as they chose.
            </p>
            <UButton class="mt-3" size="sm" label="Send me a test notice" :loading="sending" @click="sendNotice" />
        </UCard>
        <a :href="siteUrl('/examples')" target="_blank" class="block">
            <UCard class="h-full transition hover:ring-primary">
                <div class="mb-2 flex items-center gap-2 font-medium">
                    <UIcon name="i-lucide-globe" class="size-5 text-primary" />
                    Public site example
                    <UIcon name="i-lucide-external-link" class="size-3.5 text-muted" />
                </div>
                <p class="text-sm text-muted">
                    Server rendering, SEO tags, prefetching links, local time, responsive images in Markdown and a
                    public realtime channel.
                </p>
            </UCard>
        </a>
    </div>
</template>
