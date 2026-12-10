<script setup lang="ts">
// "Continue with Google" and the like, under the admin's login form (modules/social_login).
// Plain links: the provider's page is a full navigation, not an Inertia visit.
import { usePage } from '@inertiajs/vue3';
import { computed } from 'vue';
import { useI18n } from '@/shared/i18n';

const NAMES: Record<string, string> = { google: 'Google', github: 'GitHub', microsoft: 'Microsoft' };

defineProps<{ on: 'login' | 'register' }>();

const { t } = useI18n();
const page = usePage();
const providers = computed(
    () => (page.props.modules.social_login as { providers: string[] } | undefined)?.providers ?? [],
);
</script>

<template>
    <div v-if="providers.length" class="mt-4 space-y-3">
        <USeparator :label="t('or')" />
        <UButton
            v-for="provider in providers"
            :key="provider"
            :label="t('Continue with :provider', { provider: NAMES[provider] ?? provider })"
            :href="`/auth/${provider}/redirect`"
            external
            color="neutral"
            variant="outline"
            block
        />
    </div>
</template>
