<script setup lang="ts">
// "Continue with Google" and the like, under the site's login and sign-up forms (modules/social_login).
// Plain links: the provider's page is a full navigation, not an Inertia visit.
import { usePage } from '@inertiajs/vue3';
import { computed } from 'vue';
import { Button } from '@/site/components/ui/button';
import { Separator } from '@/site/components/ui/separator';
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
    <div v-if="providers.length" class="mt-4 grid gap-3">
        <div class="flex items-center gap-3 text-xs text-muted-foreground">
            <Separator class="flex-1" />
            {{ t(`or`) }}
            <Separator class="flex-1" />
        </div>
        <Button v-for="provider in providers" :key="provider" variant="outline" class="w-full" as-child>
            <a :href="`/auth/${provider}/redirect`">{{
                t(`Continue with :provider`, { provider: NAMES[provider] ?? provider })
            }}</a>
        </Button>
    </div>
</template>
