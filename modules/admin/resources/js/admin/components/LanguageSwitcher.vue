<script setup lang="ts">
import { router, usePage } from '@inertiajs/vue3';
import type { DropdownMenuItem } from '@nuxt/ui';
import { computed } from 'vue';
import { LANGUAGE_NAMES, useI18n } from '@/shared/i18n';

const page = usePage();
const { t } = useI18n();

const items = computed<DropdownMenuItem[]>(() =>
    page.props.locales.map((locale) => ({
        label: LANGUAGE_NAMES[locale] ?? locale,
        type: 'checkbox' as const,
        checked: locale === page.props.locale,
        onSelect: () => router.put('/locale', { locale }, { preserveScroll: true }),
    })),
);
</script>

<template>
    <UDropdownMenu v-if="page.props.locales.length > 1" :items="items">
        <UButton
            icon="i-lucide-languages"
            color="neutral"
            variant="ghost"
            :label="page.props.locale.toUpperCase()"
            :aria-label="t('Language: :code', { code: page.props.locale.toUpperCase() })"
        />
    </UDropdownMenu>
</template>
