<script setup lang="ts">
import { Head, usePage } from '@inertiajs/vue3';

defineProps<{ title: string; description?: string }>();

const page = usePage();
</script>

<template>
    <Head :title="title" />

    <UApp>
        <div class="flex min-h-screen flex-col items-center justify-center gap-6 bg-muted px-4 py-12">
            <div class="flex items-center gap-2 text-lg font-semibold">
                <UIcon name="i-lucide-panels-top-left" class="size-6 text-primary" />
                {{ page.props.appName }} <span class="font-normal text-muted">Admin</span>
            </div>

            <UCard class="w-full max-w-sm">
                <template #header>
                    <h1 class="text-lg font-semibold text-highlighted">{{ title }}</h1>
                    <p v-if="description" class="mt-1 text-sm text-muted">{{ description }}</p>
                </template>

                <UAlert
                    v-if="page.props.status"
                    class="mb-4"
                    color="success"
                    variant="subtle"
                    icon="i-lucide-circle-check"
                    :title="page.props.status"
                />

                <slot />
            </UCard>
        </div>
    </UApp>
</template>
