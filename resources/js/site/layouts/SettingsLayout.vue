<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { Button } from '@/site/components/ui/button';

defineProps<{ title: string; description?: string }>();

const page = usePage();

const sections = [
    { label: 'Profile', href: '/settings/profile' },
    { label: 'Password', href: '/settings/password' },
    { label: 'Two-factor authentication', href: '/settings/two-factor' },
];
</script>

<template>
    <SiteLayout :title="title">
        <div class="mb-8">
            <h1 class="text-2xl font-semibold tracking-tight">Account settings</h1>
            <p class="text-muted-foreground">Manage your profile and how you sign in.</p>
        </div>

        <div class="flex flex-col gap-8 md:flex-row">
            <nav class="flex gap-1 overflow-x-auto md:w-56 md:shrink-0 md:flex-col">
                <Button
                    v-for="section in sections"
                    :key="section.href"
                    as-child
                    variant="ghost"
                    class="justify-start"
                    :class="page.url.startsWith(section.href) ? 'bg-muted font-medium' : 'text-muted-foreground'"
                >
                    <Link :href="section.href">{{ section.label }}</Link>
                </Button>
            </nav>

            <section class="max-w-xl flex-1">
                <h2 class="text-lg font-medium">{{ title }}</h2>
                <p v-if="description" class="mb-6 text-sm text-muted-foreground">{{ description }}</p>
                <slot />
            </section>
        </div>
    </SiteLayout>
</template>
