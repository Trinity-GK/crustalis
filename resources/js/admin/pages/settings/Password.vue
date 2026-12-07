<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import AdminAccountLayout from '@/admin/layouts/AdminAccountLayout.vue';
import { useI18n } from '@/shared/i18n';

const form = useForm({ current_password: '', password: '', password_confirmation: '' });

function submit(): void {
    form.put('/settings/password', { preserveScroll: true, onFinish: () => form.reset() });
}

const { t } = useI18n();
</script>

<template>
    <AdminAccountLayout :title="t('Password')" :description="t('Changing it signs you out on every other device.')">
        <form class="space-y-5" @submit.prevent="submit">
            <UFormField
                :label="t('Current password')"
                name="current_password"
                required
                :error="form.errors.current_password"
            >
                <UInput
                    v-model="form.current_password"
                    type="password"
                    autocomplete="current-password"
                    class="w-full"
                />
            </UFormField>
            <UFormField
                :label="t('New password')"
                name="password"
                required
                :help="t('At least 12 characters, with upper and lower case letters and a number.')"
                :error="form.errors.password"
            >
                <UInput v-model="form.password" type="password" autocomplete="new-password" class="w-full" />
            </UFormField>
            <UFormField :label="t('Confirm new password')" name="password_confirmation" required>
                <UInput
                    v-model="form.password_confirmation"
                    type="password"
                    autocomplete="new-password"
                    class="w-full"
                />
            </UFormField>
            <UButton type="submit" :label="t('Update password')" :loading="form.processing" />
        </form>
    </AdminAccountLayout>
</template>
