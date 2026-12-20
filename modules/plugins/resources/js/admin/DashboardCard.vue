<script setup lang="ts">
import { useI18n } from '@/shared/i18n';
import type { PluginScreen as Screen } from '@/shared/types';
import PluginScreen from './components/PluginScreen.vue';

// The overview cards of the plugins on for this site that show one (DashboardHooks::dashboard).
defineProps<{ data: { cards: { key: string; link: string | null; card: Screen }[] } }>();

const { t } = useI18n();
</script>

<template>
    <div class="grid gap-6 lg:grid-cols-2">
        <UCard v-for="item in data.cards" :key="item.key">
            <template #header>
                <div class="flex items-center justify-between gap-4">
                    <p class="font-medium text-highlighted">{{ item.card.title }}</p>
                    <UButton
                        v-if="item.link"
                        :to="item.link"
                        :aria-label="t('Open')"
                        icon="i-lucide-arrow-right"
                        color="neutral"
                        variant="ghost"
                        size="sm"
                    />
                </div>
                <p v-if="item.card.description" class="text-xs text-muted">{{ item.card.description }}</p>
            </template>
            <PluginScreen :screen="item.card" :base="`/admin/plugins/${item.key}/screens`" />
        </UCard>
    </div>
</template>
