<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import PageCards from '@modules/pages/resources/js/site/components/PageCards.vue';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { Button } from '@/site/components/ui/button';
import type { LocalizedPage } from '@/shared/types';
import { useI18n } from '@/shared/i18n';

const { t } = useI18n();

defineProps<{ pages: LocalizedPage[] }>();

const page = usePage();
</script>

<template>
    <!-- No title: the home page is titled with the site name alone, as the server sends it. -->
    <SiteLayout>
        <section class="mb-14 max-w-2xl">
            <h1 class="text-4xl font-semibold tracking-tight text-balance sm:text-5xl">{{ page.props.appName }}</h1>
            <p class="mt-4 text-lg text-muted-foreground">
                {{ page.props.site.tagline }}
            </p>
            <div v-if="!page.props.auth.user && page.props.canRegister" class="mt-6 flex gap-3">
                <Button as-child size="lg"><Link prefetch href="/register">{{ t(`Create an account`) }}</Link></Button>
                <Button as-child size="lg" variant="outline"
                    ><Link prefetch href="/login">{{ t(`Log in`) }}</Link></Button
                >
            </div>
        </section>

        <h2 class="mb-4 text-sm font-medium tracking-wide text-muted-foreground uppercase">{{ t(`Latest pages`) }}</h2>

        <p v-if="pages.length === 0" class="text-muted-foreground">{{ t(`Nothing has been published yet.`) }}</p>

        <PageCards :pages="pages" />
    </SiteLayout>
</template>
