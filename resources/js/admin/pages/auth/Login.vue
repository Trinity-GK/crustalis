<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import AdminAuthLayout from '@/admin/layouts/AdminAuthLayout.vue';
import { useI18n } from '@/shared/i18n';

const form = useForm({ email: '', password: '', remember: false });

function submit(): void {
    form.post('/login', { onFinish: () => form.reset('password') });
}

const { t } = useI18n();
</script>

<template>
    <AdminAuthLayout :title="t('Sign in')" :description="t('Staff only. Every sign-in needs your 2FA code.')">
        <form class="space-y-4" @submit.prevent="submit">
            <UFormField :label="t('Email')" name="email" :error="form.errors.email">
                <UInput v-model="form.email" type="email" autocomplete="username" class="w-full" required autofocus />
            </UFormField>

            <UFormField :label="t('Password')" name="password" :error="form.errors.password">
                <UInput
                    v-model="form.password"
                    type="password"
                    autocomplete="current-password"
                    class="w-full"
                    required
                />
            </UFormField>

            <div class="flex items-center justify-between">
                <UCheckbox v-model="form.remember" :label="t('Remember me')" />
                <ULink to="/forgot-password" class="text-sm text-muted hover:text-default">{{
                    t('Forgot password?')
                }}</ULink>
            </div>

            <UButton type="submit" :label="t('Sign in')" block :loading="form.processing" />
        </form>
    </AdminAuthLayout>
</template>
