<script setup lang="ts">
import type { DropdownMenuItem } from '@nuxt/ui';
import { computed } from 'vue';
import { useI18n } from '@/shared/i18n';
import { type ThemePreference, useTheme } from '@/shared/theme';

const { t } = useI18n();
const { preference, set } = useTheme();

const items = computed<DropdownMenuItem[]>(() =>
    (
        [
            ['system', t('System'), 'i-lucide-monitor'],
            ['light', t('Light'), 'i-lucide-sun'],
            ['dark', t('Dark'), 'i-lucide-moon'],
        ] as [ThemePreference, string, string][]
    ).map(([value, label, icon]) => ({
        label,
        icon,
        type: 'checkbox' as const,
        checked: preference.value === value,
        onSelect: () => set(value),
    })),
);
</script>

<template>
    <UDropdownMenu :items="items">
        <UButton
            :icon="
                preference === 'dark' ? 'i-lucide-moon' : preference === 'light' ? 'i-lucide-sun' : 'i-lucide-monitor'
            "
            color="neutral"
            variant="ghost"
            :aria-label="t('Theme')"
        />
    </UDropdownMenu>
</template>
