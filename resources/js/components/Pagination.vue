<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import type { PaginationLink } from '@/types';

defineProps<{ links: PaginationLink[] }>();

function label(raw: string): string {
    return raw.replace('&laquo;', '«').replace('&raquo;', '»');
}
</script>

<template>
    <nav v-if="links.length > 3" class="mt-6 flex flex-wrap gap-1" aria-label="Pagination">
        <template v-for="(link, index) in links" :key="index">
            <Link
                v-if="link.url"
                :href="link.url"
                class="rounded-md border px-3 py-1 text-sm"
                :class="link.active ? 'border-indigo-600 bg-indigo-600 text-white' : 'border-zinc-300 bg-white'"
                preserve-scroll
            >
                {{ label(link.label) }}
            </Link>
            <span v-else class="rounded-md border border-zinc-200 px-3 py-1 text-sm text-zinc-400">
                {{ label(link.label) }}
            </span>
        </template>
    </nav>
</template>
