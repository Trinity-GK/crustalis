<script setup lang="ts">
import Icon from '@/shared/components/Icon.vue';
import { Link } from '@inertiajs/vue3';
import { Card, CardDescription, CardFooter, CardHeader, CardTitle } from '@/site/components/ui/card';
import type { LocalizedPage } from '@/shared/types';
import { formatDate, useI18n } from '@/shared/i18n';

defineProps<{ pages: LocalizedPage[] }>();

const { locale } = useI18n();

function published(date: string | null): string {
    return date ? formatDate(date, locale.value) : '';
}
</script>

<template>
    <div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
        <Card v-for="item in pages" :key="item.id" class="group relative transition-shadow hover:shadow-md">
            <CardHeader>
                <CardTitle class="text-lg">
                    <Link prefetch :href="item.url" class="after:absolute after:inset-0">{{ item.title }}</Link>
                </CardTitle>
                <CardDescription v-if="item.excerpt" class="line-clamp-3">{{ item.excerpt }}</CardDescription>
            </CardHeader>
            <CardFooter class="mt-auto justify-between text-sm text-muted-foreground">
                <span>{{ published(item.published_at) }}</span>
                <Icon name="lucide:arrow-right" class="size-4 transition-transform group-hover:translate-x-1" />
            </CardFooter>
        </Card>
    </div>
</template>
