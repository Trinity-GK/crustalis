<script setup lang="ts">
import { Head, Link } from '@inertiajs/vue3';
import { Button } from '@/site/components/ui/button';
import { useI18n } from '@/shared/i18n';

const { t } = useI18n();

defineProps<{ error: { status: number; message: string } }>();
</script>

<template>
    <Head :title="String(error.status)" />

    <main class="flex min-h-screen flex-col items-center justify-center gap-4 px-6 text-center">
        <p class="text-sm font-medium text-primary">{{ error.status }}</p>
        <h1 class="text-3xl font-semibold tracking-tight">{{ error.message }}</h1>
        <Button as-child variant="outline" class="mt-2"><Link prefetch href="/">{{ t(`Go home`) }}</Link></Button>
    </main>
</template>
