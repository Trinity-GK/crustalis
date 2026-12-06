<script setup lang="ts">
import AppLayout from '@/layouts/AppLayout.vue';
import type { CmsPage } from '@/types';

defineProps<{ page: CmsPage }>();
</script>

<template>
    <AppLayout :title="page.title">
        <article class="card mx-auto max-w-3xl">
            <p
                v-if="page.status === 'draft'"
                class="mb-4 inline-block rounded bg-amber-100 px-2 py-1 text-xs text-amber-800"
            >
                Draft: only staff can see this page.
            </p>
            <h1 class="text-3xl font-semibold">{{ page.title }}</h1>
            <p v-if="page.excerpt" class="mt-2 text-lg text-zinc-600">{{ page.excerpt }}</p>
            <!-- Rendered as escaped text on purpose: never v-html user content without sanitizing it first. -->
            <div class="mt-6 leading-relaxed whitespace-pre-line">{{ page.body }}</div>
        </article>
    </AppLayout>
</template>
