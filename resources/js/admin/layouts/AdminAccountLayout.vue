<script setup lang="ts">
import { Head, usePage } from '@inertiajs/vue3';
import type { NavigationMenuItem } from '@nuxt/ui';
import { computed } from 'vue';
import { settingsNav } from 'virtual:cms-modules/admin';
import { useI18n } from '@/shared/i18n';
import type { SharedProps } from '@/shared/types';

// Sits inside AdminLayout on account pages (named layout `account`); pages set its heading through <PageMeta>.
defineProps<{ title?: string; description?: string }>();

const page = usePage();
const { t } = useI18n();

const sections = computed<NavigationMenuItem[]>(() => [
    {
        label: t('Profile'),
        icon: 'i-lucide-user',
        to: '/settings/profile',
        active: page.url.startsWith('/settings/profile'),
    },
    {
        label: t('Password'),
        icon: 'i-lucide-key-round',
        to: '/settings/password',
        active: page.url.startsWith('/settings/password'),
    },
    {
        label: t('Two-factor authentication'),
        icon: 'i-lucide-shield-check',
        to: '/settings/two-factor',
        active: page.url.startsWith('/settings/two-factor'),
    },
    // Entries installed modules add, such as passkeys.
    ...settingsNav
        .flatMap((nav) => nav({ t, props: page.props as unknown as SharedProps }))
        .map((entry) => ({ ...entry, active: page.url.startsWith(entry.to) })),
    {
        label: t('Sessions'),
        icon: 'i-lucide-monitor-smartphone',
        to: '/settings/sessions',
        active: page.url.startsWith('/settings/sessions'),
    },
    {
        label: t('Your data'),
        icon: 'i-lucide-database',
        to: '/settings/account',
        active: page.url.startsWith('/settings/account'),
    },
]);
</script>

<template>
    <Head :title="title" />

    <div>
        <UNavigationMenu :items="sections" highlight class="mb-6 border-b border-default" />

        <div class="max-w-xl">
            <h2 class="text-lg font-semibold text-highlighted">{{ title }}</h2>
            <p v-if="description" class="mb-6 text-sm text-muted">{{ description }}</p>
            <UAlert
                v-if="page.props.notice"
                :title="page.props.notice"
                color="warning"
                variant="subtle"
                icon="i-lucide-shield-alert"
                class="mb-6"
            />
            <slot />
        </div>
    </div>
</template>
