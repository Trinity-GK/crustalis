<script setup lang="ts">
// A page's title (and, on account and sign-in pages, its description) for the persistent layout
// around it, like Nuxt's definePageMeta. Renders nothing itself. The layout stays mounted while
// pages change (see the layout resolver in resources/js/admin/app.ts), so pages describe themselves
// instead of wrapping themselves in a layout.
import { setLayoutProps, usePage } from '@inertiajs/vue3';
import { watchEffect } from 'vue';
import { useI18n } from '@/shared/i18n';

const props = defineProps<{ title: string; description?: string }>();

const page = usePage();
const { t } = useI18n();

watchEffect(() => {
    if (page.component.startsWith('auth/')) {
        setLayoutProps('auth', { title: props.title, description: props.description });
    } else if (page.component.startsWith('settings/')) {
        setLayoutProps('app', { title: t('My account') });
        setLayoutProps('account', { title: props.title, description: props.description });
    } else {
        setLayoutProps('app', { title: props.title });
    }
});
</script>

<template>
    <slot />
</template>
