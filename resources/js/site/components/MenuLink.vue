<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import Icon from '@/shared/components/Icon.vue';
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
        class="inline-flex items-center gap-1.5"
        ><Icon v-if="link.icon" :name="link.icon" class="size-4 shrink-0" />{{ link.label }}</a
    >
    <Link v-else prefetch :href="link.url" class="inline-flex items-center gap-1.5"
        ><Icon v-if="link.icon" :name="link.icon" class="size-4 shrink-0" />{{ link.label }}</Link
    >
</template>
