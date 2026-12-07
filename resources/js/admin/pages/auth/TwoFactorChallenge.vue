<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { ref } from 'vue';
import AdminAuthLayout from '@/admin/layouts/AdminAuthLayout.vue';
import { useI18n } from '@/shared/i18n';

const usingRecoveryCode = ref(false);
const form = useForm({ code: '', recovery_code: '' });

function toggle(): void {
    usingRecoveryCode.value = !usingRecoveryCode.value;
    form.reset();
    form.clearErrors();
}

function submit(): void {
    form.post('/two-factor-challenge', { onFinish: () => form.reset() });
}

const { t } = useI18n();
</script>

<template>
    <AdminAuthLayout
        :title="t('Two-factor authentication')"
        :description="
            usingRecoveryCode
                ? t('Enter one of your recovery codes.')
                : t('Enter the 6-digit code from your authenticator app.')
        "
    >
        <form class="space-y-4" @submit.prevent="submit">
            <UFormField v-if="!usingRecoveryCode" :label="t('Code')" name="code" :error="form.errors.code">
                <UInput
                    v-model="form.code"
                    inputmode="numeric"
                    maxlength="7"
                    autocomplete="one-time-code"
                    class="w-full"
                    :ui="{ base: 'text-center font-mono text-lg tracking-[0.5em]' }"
                    required
                    autofocus
                />
            </UFormField>

            <UFormField v-else :label="t('Recovery code')" name="recovery_code" :error="form.errors.recovery_code">
                <UInput
                    v-model="form.recovery_code"
                    autocomplete="off"
                    maxlength="32"
                    class="w-full font-mono"
                    required
                />
            </UFormField>

            <UButton type="submit" :label="t('Verify')" block :loading="form.processing" />

            <div class="flex justify-between text-sm">
                <UButton
                    variant="link"
                    color="primary"
                    class="px-0"
                    :label="usingRecoveryCode ? t('Use an authenticator code') : t('Use a recovery code')"
                    @click="toggle"
                />
                <ULink to="/login" class="text-muted hover:text-default">{{ t('Start over') }}</ULink>
            </div>
        </form>
    </AdminAuthLayout>
</template>
