<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { Button } from '@/site/components/ui/button';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';

// Opening the link only asks: a click unsubscribes, so link checkers in mail filters can't.
const props = defineProps<{ token: string; campaign: number | null; subscribed: boolean }>();
const { t } = useI18n();

function unsubscribe(): void {
    const query = props.campaign ? `?campaign=${props.campaign}` : '';
    router.post(
        `${route('newsletter.site.unsubscribe', { token: props.token })}${query}`,
        {},
        { preserveScroll: true },
    );
}
</script>

<template>
    <SiteLayout :title="t('Unsubscribe')">
        <h1 class="mb-4 text-3xl font-semibold tracking-tight">{{ t('Unsubscribe') }}</h1>
        <template v-if="subscribed">
            <p class="mb-6 max-w-xl">{{ t('Stop getting the newsletter at this address?') }}</p>
            <Button @click="unsubscribe">{{ t('Unsubscribe') }}</Button>
        </template>
        <p v-else class="max-w-xl" role="status">
            {{ t("You're unsubscribed. You won't get the newsletter anymore.") }}
        </p>
    </SiteLayout>
</template>
