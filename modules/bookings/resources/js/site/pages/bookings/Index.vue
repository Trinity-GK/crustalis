<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { useI18n } from '@/shared/i18n';

// Server side: modules/bookings/src/site.rs `index`.
defineProps<{
    services: { name: string; slug: string; description: string; minutes: number }[];
}>();

const { t } = useI18n();
</script>

<template>
    <SiteLayout :title="t('Book a time')">
        <h1 class="mb-8 text-3xl font-semibold tracking-tight">{{ t('Book a time') }}</h1>
        <p v-if="!services.length" class="text-muted-foreground">{{ t('Nothing can be booked at the moment.') }}</p>
        <ul class="grid gap-4 sm:grid-cols-2">
            <li v-for="service in services" :key="service.slug" class="rounded-lg border p-5">
                <h2 class="text-xl font-semibold">
                    <Link :href="`/bookings/${service.slug}`" class="hover:underline">{{ service.name }}</Link>
                </h2>
                <p class="mt-1 text-sm text-muted-foreground">
                    {{ t(':count minutes', { count: String(service.minutes) }) }}
                </p>
                <p v-if="service.description" class="mt-3">{{ service.description }}</p>
            </li>
        </ul>
    </SiteLayout>
</template>
