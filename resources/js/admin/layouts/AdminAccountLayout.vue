<script setup lang="ts">
import { Head, usePage } from '@inertiajs/vue3';
import type { NavigationMenuItem } from '@nuxt/ui';
import { computed } from 'vue';
import { settingsNav } from 'virtual:cms-modules/admin';
import { settingsOrder, sortSettings } from '@/shared/settings-order';
import { useI18n } from '@/shared/i18n';
import type { SharedProps } from '@/shared/types';

// Sits inside AdminLayout on account pages (named layout `account`); pages set its heading through <PageMeta>.
defineProps<{ title?: string; description?: string }>();

const page = usePage();
const { t } = useI18n();

const entries = computed(() => [
    {
        label: t('Two-factor authentication'),
        icon: 'i-lucide-shield-check',
        to: '/settings/two-factor',
        order: settingsOrder.twoFactor,
    },
    // Entries installed modules add: the profile, password, sessions and data pages (accounts),
    // passkeys.
    ...settingsNav.flatMap((nav) => nav({ t, props: page.props as unknown as SharedProps })),
]);

const sections = computed<NavigationMenuItem[]>(() =>
    sortSettings(entries.value).map(({ order: _order, ...entry }) => ({
        ...entry,
        active: page.url.startsWith(entry.to),
    })),
);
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
