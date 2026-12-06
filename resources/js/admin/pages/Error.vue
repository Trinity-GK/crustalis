<script setup lang="ts">
import { Head } from '@inertiajs/vue3';

defineProps<{ error: { status: number; message: string } }>();
</script>

<template>
    <Head :title="String(error.status)" />

    <UApp>
        <main class="flex min-h-screen flex-col items-center justify-center gap-3 px-6 text-center">
            <p class="text-sm font-medium text-primary">{{ error.status }}</p>
            <h1 class="text-2xl font-semibold text-highlighted">{{ error.message }}</h1>
            <UButton label="Back to the admin panel" color="neutral" variant="outline" to="/admin" class="mt-2" />
        </main>
    </UApp>
</template>
