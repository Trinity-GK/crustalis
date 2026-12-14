<script setup lang="ts">
import PageMeta from '@/admin/components/PageMeta.vue';
import { router, useForm, usePage } from '@inertiajs/vue3';
import { useI18n } from '@/shared/i18n';

const form = useForm({ password: '' });

const page = usePage();
const { t } = useI18n();

// Back where the protected screen was asked for from, or the overview when this page was opened directly.
function cancel(): void {
    if (window.history.length > 1) window.history.back();
    else router.visit('/admin');
}
</script>

<template>
    <PageMeta
        :title="t('Confirm your password')"
        :description="
            t(
                'This is a sensitive action. Confirm your password to continue; you won\'t be asked again for three hours.',
            )
        "
    />
    <form class="space-y-4" @submit.prevent="form.post('/confirm-password', { onFinish: () => form.reset() })">
        <UFormField :label="t('Password')" name="password" :error="form.errors.password">
            <UInput
                v-model="form.password"
                type="password"
                autocomplete="current-password"
                class="w-full"
                required
                autofocus
            />
        </UFormField>
        <UButton type="submit" :label="t('Confirm')" block :loading="form.processing" />
        <div class="flex items-center justify-between text-sm">
            <UButton :label="t('Cancel')" color="neutral" variant="link" class="px-0" @click="cancel" />
            <ULink v-if="page.props.accountPages" to="/forgot-password" class="text-muted hover:text-highlighted">{{
                t('Forgot password?')
            }}</ULink>
        </div>
    </form>
</template>
