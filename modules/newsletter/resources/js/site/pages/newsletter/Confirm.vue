<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { Button } from '@/site/components/ui/button';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';

// Opening the link only asks: a click confirms, so link checkers in mail filters can't.
const props = defineProps<{ token: string }>();
const { t } = useI18n();

function confirm(): void {
    router.post(route('newsletter.site.confirm', { token: props.token }), {}, { preserveScroll: true });
}
</script>

<template>
    <SiteLayout :title="t('Newsletter')">
        <h1 class="mb-4 text-3xl font-semibold tracking-tight">{{ t('Newsletter') }}</h1>
        <p class="mb-6 max-w-xl">{{ t('Start getting the newsletter at this address?') }}</p>
        <Button @click="confirm">{{ t('Confirm') }}</Button>
    </SiteLayout>
</template>
