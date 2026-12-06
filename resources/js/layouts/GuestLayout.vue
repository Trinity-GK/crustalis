<script setup lang="ts">
import { Head, Link, usePage } from '@inertiajs/vue3';

defineProps<{ title: string }>();

const page = usePage();
</script>

<template>
    <Head :title="title" />

    <div class="flex min-h-screen flex-col items-center justify-center bg-zinc-50 px-4 py-12 text-zinc-900">
        <Link href="/" class="mb-6 text-lg font-semibold">{{ page.props.appName }}</Link>

        <div class="card w-full max-w-md">
            <h1 class="mb-6 text-xl font-semibold">{{ title }}</h1>

            <div
                v-if="page.props.status"
                role="status"
                class="mb-4 rounded-md border border-green-200 bg-green-50 px-3 py-2 text-sm text-green-800"
            >
                {{ page.props.status }}
            </div>

            <slot />
        </div>
    </div>
</template>
