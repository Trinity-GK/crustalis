<script setup lang="ts">
import { Button } from '@/site/components/ui/button';
import { Separator } from '@/site/components/ui/separator';
import { useI18n } from '@/shared/i18n';
import { SOCIAL_NAMES } from '@/shared/social';

// Plain links: the provider's page is a full navigation, not an Inertia visit.
defineProps<{ providers: string[] }>();

const { t } = useI18n();
</script>

<template>
    <div v-if="providers.length" class="grid gap-3">
        <div class="flex items-center gap-3 text-xs text-muted-foreground">
            <Separator class="flex-1" />
            {{ t(`or`) }}
            <Separator class="flex-1" />
        </div>
        <Button v-for="provider in providers" :key="provider" variant="outline" class="w-full" as-child>
            <a :href="`/auth/${provider}/redirect`">{{
                t(`Continue with :provider`, { provider: SOCIAL_NAMES[provider] ?? provider })
            }}</a>
        </Button>
    </div>
</template>
