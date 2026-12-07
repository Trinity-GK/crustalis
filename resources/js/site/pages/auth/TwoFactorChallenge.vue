<script setup lang="ts">
import { Link, useForm } from '@inertiajs/vue3';
import { ref } from 'vue';
import InputError from '@/site/components/InputError.vue';
import AuthLayout from '@/site/layouts/AuthLayout.vue';
import { Button } from '@/site/components/ui/button';
import { Input } from '@/site/components/ui/input';
import { Label } from '@/site/components/ui/label';
import { useI18n } from '@/shared/i18n';

const { t } = useI18n();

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
</script>

<template>
    <AuthLayout
        :title="t(`Two-factor authentication`)"
        :description="
            usingRecoveryCode
                ? t(`Enter one of your recovery codes. Each one works once.`)
                : t(`Enter the 6-digit code from your authenticator app.`)
        "
    >
        <form class="grid gap-4" @submit.prevent="submit">
            <div v-if="!usingRecoveryCode" class="grid gap-2">
                <Label for="code">{{ t(`Code`) }}</Label>
                <Input
                    id="code"
                    v-model="form.code"
                    class="text-center font-mono text-lg tracking-[0.5em]"
                    inputmode="numeric"
                    maxlength="7"
                    autocomplete="one-time-code"
                    required
                    autofocus
                    :aria-invalid="Boolean(form.errors.code)"
                />
                <InputError :message="form.errors.code" />
            </div>

            <div v-else class="grid gap-2">
                <Label for="recovery_code">{{ t(`Recovery code`) }}</Label>
                <Input
                    id="recovery_code"
                    v-model="form.recovery_code"
                    class="font-mono"
                    autocomplete="off"
                    maxlength="32"
                    required
                    autofocus
                    :aria-invalid="Boolean(form.errors.recovery_code)"
                />
                <InputError :message="form.errors.recovery_code" />
            </div>

            <Button type="submit" class="w-full" :disabled="form.processing">{{ t(`Verify`) }}</Button>

            <div class="flex justify-between text-sm">
                <button type="button" class="text-primary hover:underline" @click="toggle">
                    {{ usingRecoveryCode ? t(`Use an authenticator code`) : t(`Use a recovery code`) }}
                </button>
                <Link prefetch href="/login" class="text-muted-foreground hover:text-foreground">{{
                    t(`Start over`)
                }}</Link>
            </div>
        </form>
    </AuthLayout>
</template>
