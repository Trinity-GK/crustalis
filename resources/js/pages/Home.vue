<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import AppLayout from '@/layouts/AppLayout.vue';
import type { CmsPage } from '@/types';

defineProps<{ pages: CmsPage[] }>();
</script>

<template>
    <AppLayout title="Home">
        <h1 class="mb-6 text-3xl font-semibold">Latest pages</h1>

        <p v-if="pages.length === 0" class="text-zinc-600">Nothing has been published yet.</p>

        <ul class="grid gap-4 sm:grid-cols-2">
            <li v-for="page in pages" :key="page.id" class="card">
                <Link :href="`/pages/${page.slug}`" class="text-lg font-medium text-indigo-700 hover:underline">
                    {{ page.title }}
                </Link>
                <p v-if="page.excerpt" class="mt-2 text-sm text-zinc-600">{{ page.excerpt }}</p>
            </li>
        </ul>
    </AppLayout>
</template>
