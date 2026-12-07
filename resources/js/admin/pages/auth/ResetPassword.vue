<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import AdminAuthLayout from '@/admin/layouts/AdminAuthLayout.vue';
import { useI18n } from '@/shared/i18n';

const props = defineProps<{ token: string; email: string }>();

const form = useForm({ token: props.token, email: props.email, password: '', password_confirmation: '' });

function submit(): void {
    form.post('/reset-password', { onFinish: () => form.reset('password', 'password_confirmation') });
}

const { t } = useI18n();
</script>

<template>
    <AdminAuthLayout :title="t('Choose a new password')">
        <form class="space-y-4" @submit.prevent="submit">
            <UFormField :label="t('Email')" name="email" :error="form.errors.email">
                <UInput v-model="form.email" type="email" autocomplete="username" class="w-full" readonly />
            </UFormField>

            <UFormField
                :label="t('New password')"
                name="password"
                :help="t('At least 12 characters, with upper and lower case letters and a number.')"
                :error="form.errors.password"
            >
                <UInput
                    v-model="form.password"
                    type="password"
                    autocomplete="new-password"
                    class="w-full"
                    required
                    autofocus
                />
            </UFormField>

            <UFormField :label="t('Confirm new password')" name="password_confirmation">
                <UInput
                    v-model="form.password_confirmation"
                    type="password"
                    autocomplete="new-password"
                    class="w-full"
                    required
                />
            </UFormField>

            <UButton type="submit" :label="t('Reset password')" block :loading="form.processing" />
        </form>
    </AdminAuthLayout>
</template>
