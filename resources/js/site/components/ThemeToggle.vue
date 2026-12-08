<script setup lang="ts">
import Icon from '@/shared/components/Icon.vue';
import { computed } from 'vue';
import { Button } from '@/site/components/ui/button';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuTrigger,
} from '@/site/components/ui/dropdown-menu';
import { useI18n } from '@/shared/i18n';
import { type ThemePreference, useTheme } from '@/shared/theme';

const { t } = useI18n();
const { preference, set } = useTheme();

const options = computed(() => [
    { value: 'system' as ThemePreference, label: t('System'), icon: 'lucide:monitor' },
    { value: 'light' as ThemePreference, label: t('Light'), icon: 'lucide:sun' },
    { value: 'dark' as ThemePreference, label: t('Dark'), icon: 'lucide:moon' },
]);
</script>

<template>
    <DropdownMenu>
        <DropdownMenuTrigger as-child>
            <Button variant="ghost" size="icon-sm" :aria-label="t('Theme')">
                <Icon name="lucide:sun" class="dark:hidden" />
                <Icon name="lucide:moon" class="hidden dark:block" />
            </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
            <DropdownMenuItem
                v-for="option in options"
                :key="option.value"
                :class="option.value === preference ? 'font-medium' : ''"
                @select="set(option.value)"
            >
                <Icon :name="option.icon" /> {{ option.label }}
            </DropdownMenuItem>
        </DropdownMenuContent>
    </DropdownMenu>
</template>
