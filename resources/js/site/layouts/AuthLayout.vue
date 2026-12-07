<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import SeoHead from '@/site/components/SeoHead.vue';
import FlashMessage from '@/site/components/FlashMessage.vue';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/site/components/ui/card';

defineProps<{ title: string; description?: string }>();

const page = usePage();
</script>

<template>
    <SeoHead :title="title" :description="description" noindex />

    <div class="flex min-h-screen flex-col items-center justify-center gap-6 bg-muted px-4 py-12">
        <Link prefetch href="/" class="text-lg font-semibold tracking-tight">{{ page.props.appName }}</Link>

        <Card class="w-full max-w-sm">
            <CardHeader>
                <CardTitle class="text-xl">{{ title }}</CardTitle>
                <CardDescription v-if="description">{{ description }}</CardDescription>
            </CardHeader>
            <CardContent class="grid gap-4">
                <FlashMessage />
                <slot />
            </CardContent>
        </Card>

        <slot name="footer" />
    </div>
</template>
