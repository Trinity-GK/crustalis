<script setup lang="ts">
import { EyeOff } from '@lucide/vue';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { Alert, AlertDescription } from '@/site/components/ui/alert';
import type { CmsPage } from '@/shared/types';

const props = defineProps<{ page: CmsPage; bodyHtml: string }>();

const published = props.page.published_at
    ? new Date(props.page.published_at).toLocaleDateString(undefined, { dateStyle: 'long' })
    : null;
</script>

<template>
    <SiteLayout :title="page.title">
        <article class="mx-auto max-w-3xl">
            <Alert v-if="page.status === 'draft'" class="mb-6">
                <EyeOff />
                <AlertDescription>This page is a draft. Only editors and admins can see it.</AlertDescription>
            </Alert>

            <header class="mb-8 border-b pb-8">
                <p v-if="published" class="mb-2 text-sm text-muted-foreground">{{ published }}</p>
                <h1 class="text-4xl font-semibold tracking-tight text-balance">{{ page.title }}</h1>
                <p v-if="page.excerpt" class="mt-3 text-xl text-muted-foreground">{{ page.excerpt }}</p>
            </header>

            <!-- bodyHtml is Markdown rendered and allowlist-sanitized on the server (src/support/markdown.rs). -->
            <!-- eslint-disable-next-line vue/no-v-html -->
            <div class="prose prose-zinc max-w-none prose-a:text-primary" v-html="bodyHtml" />
        </article>
    </SiteLayout>
</template>
