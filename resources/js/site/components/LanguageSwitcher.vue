<script setup lang="ts">
import Icon from '@/shared/components/Icon.vue';
import { router, usePage } from '@inertiajs/vue3';
import { Button } from '@/site/components/ui/button';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuTrigger,
} from '@/site/components/ui/dropdown-menu';
import { LANGUAGE_NAMES, useI18n } from '@/shared/i18n';

const page = usePage();
const { t } = useI18n();

function choose(locale: string): void {
    router.put('/locale', { locale }, { preserveScroll: true });
}
</script>

<template>
    <DropdownMenu v-if="page.props.locales.length > 1">
        <DropdownMenuTrigger as-child>
            <!-- The name holds what the button shows, so "click EN" works with voice control. -->
            <Button
                variant="ghost"
                size="sm"
                :aria-label="t('Language: :code', { code: page.props.locale.toUpperCase() })"
            >
                <Icon name="lucide:languages" />
                <span class="uppercase">{{ page.props.locale }}</span>
            </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
            <DropdownMenuItem
                v-for="locale in page.props.locales"
                :key="locale"
                :class="locale === page.props.locale ? 'font-medium' : ''"
                @select="choose(locale)"
            >
                <span :lang="locale">{{ LANGUAGE_NAMES[locale] ?? locale }}</span>
            </DropdownMenuItem>
        </DropdownMenuContent>
    </DropdownMenu>
</template>
