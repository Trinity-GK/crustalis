<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import { computed } from 'vue';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { Button } from '@/site/components/ui/button';
import { useI18n } from '@/shared/i18n';
import type { SharedProps } from '@/shared/types';
import { settingsNav } from 'virtual:cms-modules/site';
import { settingsOrder, sortSettings } from '@/shared/settings-order';

defineProps<{ title: string; description?: string }>();

const page = usePage();
const { t } = useI18n();

const sections = computed(() =>
    sortSettings([
        { label: t('Profile'), href: '/settings/profile', order: settingsOrder.profile },
        { label: t('Password'), href: '/settings/password', order: settingsOrder.password },
        { label: t('Two-factor authentication'), href: '/settings/two-factor', order: settingsOrder.twoFactor },
        // Entries installed modules add, such as passkeys and API tokens.
        ...settingsNav.flatMap((nav) => nav({ t, props: page.props as unknown as SharedProps })),
        { label: t('Sessions and devices'), href: '/settings/sessions', order: settingsOrder.sessions },
        { label: t('Your data'), href: '/settings/account', order: settingsOrder.data },
    ]),
);
</script>

<template>
    <SiteLayout :title="title" noindex>
        <div class="mb-8">
            <h1 class="text-2xl font-semibold tracking-tight">{{ t('Account settings') }}</h1>
            <p class="text-muted-foreground">{{ t('Manage your profile and how you sign in.') }}</p>
        </div>

        <div class="flex flex-col gap-8 md:flex-row">
            <nav class="flex gap-1 overflow-x-auto md:w-56 md:shrink-0 md:flex-col">
                <Button
                    v-for="section in sections"
                    :key="section.href"
                    as-child
                    variant="ghost"
                    class="justify-start"
                    :class="page.url.startsWith(section.href) ? 'bg-muted font-medium' : 'text-muted-foreground'"
                >
                    <Link prefetch :href="section.href">{{ section.label }}</Link>
                </Button>
            </nav>

            <section class="max-w-xl flex-1">
                <h2 class="text-lg font-medium">{{ title }}</h2>
                <p v-if="description" class="mb-6 text-sm text-muted-foreground">{{ description }}</p>
                <slot />
            </section>
        </div>
    </SiteLayout>
</template>
