<script setup lang="ts">
import { Head, Link } from '@inertiajs/vue3';

defineProps<{ error: { status: number; message: string } }>();
</script>

<template>
    <Head :title="String(error.status)" />

    <div class="flex min-h-screen flex-col items-center justify-center gap-4 bg-white px-6 text-zinc-600">
        <div class="flex items-center gap-4">
            <span class="border-r border-zinc-200 pr-4 text-lg font-medium text-zinc-900">{{ error.status }}</span>
            <p class="text-sm">{{ error.message }}</p>
        </div>
        <Link href="/" class="text-sm text-indigo-600 hover:underline">Go home</Link>
    </div>
</template>
