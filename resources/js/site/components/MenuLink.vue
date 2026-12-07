<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import type { MenuLink } from '@/shared/types';

// A menu link: an Inertia visit (prefetched) inside the site, a plain link when it leaves it.
defineProps<{ link: MenuLink }>();
</script>

<template>
    <a
        v-if="link.external || link.newTab"
        :href="link.url"
        :target="link.newTab ? '_blank' : undefined"
        :rel="link.newTab ? 'noopener noreferrer' : undefined"
        >{{ link.label }}</a
    >
    <Link v-else prefetch :href="link.url">{{ link.label }}</Link>
</template>
