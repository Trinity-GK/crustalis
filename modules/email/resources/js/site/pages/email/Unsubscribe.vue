<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { Button } from '@/site/components/ui/button';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';

// Server side: modules/email/src/unsubscribe.rs. Opening the link only asks: a click unsubscribes,
// so link checkers in mail filters can't.
const props = defineProps<{ token: string; offersThis: boolean; stopped: 'this' | 'all' | null }>();
const { t } = useI18n();

function unsubscribe(scope: 'this' | 'all'): void {
    router.post(route('email.unsubscribe.store', { token: props.token }), { scope }, { preserveScroll: true });
}
</script>

<template>
    <SiteLayout :title="t('Unsubscribe')">
        <h1 class="mb-4 text-3xl font-semibold tracking-tight">{{ t('Unsubscribe') }}</h1>
        <p v-if="stopped === 'all'" class="max-w-xl" role="status">
            {{ t('You won’t get marketing email from this site anymore.') }}
        </p>
        <template v-else>
            <p v-if="stopped === 'this'" class="mb-6 max-w-xl" role="status">
                {{ t('You won’t get emails like this one anymore.') }}
            </p>
            <p v-else class="mb-6 max-w-xl">{{ t('Stop getting marketing email at this address?') }}</p>
            <div class="flex flex-wrap gap-3">
                <Button v-if="offersThis && !stopped" @click="unsubscribe('this')">
                    {{ t('Only emails like this one') }}
                </Button>
                <Button :variant="offersThis && !stopped ? 'outline' : 'default'" @click="unsubscribe('all')">
                    {{ t('All marketing email') }}
                </Button>
            </div>
            <p class="mt-6 max-w-xl text-sm text-muted-foreground">
                {{ t('Emails about your account and what you asked for still arrive.') }}
            </p>
        </template>
    </SiteLayout>
</template>
