<script setup lang="ts">
import { ArrowRight } from '@lucide/vue';
import { Link, usePage } from '@inertiajs/vue3';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { Button } from '@/site/components/ui/button';
import { Card, CardDescription, CardFooter, CardHeader, CardTitle } from '@/site/components/ui/card';
import type { CmsPage } from '@/shared/types';

defineProps<{ pages: CmsPage[] }>();

const page = usePage();

function published(date: string | null): string {
    return date ? new Date(date).toLocaleDateString(undefined, { dateStyle: 'medium' }) : '';
}
</script>

<template>
    <SiteLayout title="Home">
        <section class="mb-14 max-w-2xl">
            <h1 class="text-4xl font-semibold tracking-tight text-balance sm:text-5xl">{{ page.props.appName }}</h1>
            <p class="mt-4 text-lg text-muted-foreground">
                Fast, secure publishing on Rust and Vue. Everything here is managed from the admin panel.
            </p>
            <div v-if="!page.props.auth.user && page.props.canRegister" class="mt-6 flex gap-3">
                <Button as-child size="lg"><Link href="/register">Create an account</Link></Button>
                <Button as-child size="lg" variant="outline"><Link href="/login">Log in</Link></Button>
            </div>
        </section>

        <h2 class="mb-4 text-sm font-medium tracking-wide text-muted-foreground uppercase">Latest pages</h2>

        <p v-if="pages.length === 0" class="text-muted-foreground">Nothing has been published yet.</p>

        <div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
            <Card v-for="item in pages" :key="item.id" class="group relative transition-shadow hover:shadow-md">
                <CardHeader>
                    <CardTitle class="text-lg">
                        <Link :href="`/pages/${item.slug}`" class="after:absolute after:inset-0">{{ item.title }}</Link>
                    </CardTitle>
                    <CardDescription v-if="item.excerpt" class="line-clamp-3">{{ item.excerpt }}</CardDescription>
                </CardHeader>
                <CardFooter class="mt-auto justify-between text-sm text-muted-foreground">
                    <span>{{ published(item.published_at) }}</span>
                    <ArrowRight class="size-4 transition-transform group-hover:translate-x-1" />
                </CardFooter>
            </Card>
        </div>
    </SiteLayout>
</template>
