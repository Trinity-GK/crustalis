<script setup lang="ts">
import { useI18n } from '@/shared/i18n';
import { SOCIAL_NAMES } from '@/shared/social';

// Plain links: the provider's page is a full navigation, not an Inertia visit.
defineProps<{ providers: string[] }>();

const { t } = useI18n();
</script>

<template>
    <div v-if="providers.length" class="mt-4 space-y-3">
        <USeparator :label="t('or')" />
        <UButton
            v-for="provider in providers"
            :key="provider"
            :label="t('Continue with :provider', { provider: SOCIAL_NAMES[provider] ?? provider })"
            :href="`/auth/${provider}/redirect`"
            external
            color="neutral"
            variant="outline"
            block
        />
    </div>
</template>
