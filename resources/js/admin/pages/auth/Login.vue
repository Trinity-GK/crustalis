<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import AdminAuthLayout from '@/admin/layouts/AdminAuthLayout.vue';

const form = useForm({ email: '', password: '', remember: false });

function submit(): void {
    form.post('/login', { onFinish: () => form.reset('password') });
}
</script>

<template>
    <AdminAuthLayout title="Sign in" description="Staff only. Every sign-in needs your 2FA code.">
        <form class="space-y-4" @submit.prevent="submit">
            <UFormField label="Email" name="email" :error="form.errors.email">
                <UInput v-model="form.email" type="email" autocomplete="username" class="w-full" required autofocus />
            </UFormField>

            <UFormField label="Password" name="password" :error="form.errors.password">
                <UInput
                    v-model="form.password"
                    type="password"
                    autocomplete="current-password"
                    class="w-full"
                    required
                />
            </UFormField>

            <div class="flex items-center justify-between">
                <UCheckbox v-model="form.remember" label="Remember me" />
                <ULink to="/forgot-password" class="text-sm text-muted hover:text-default">Forgot password?</ULink>
            </div>

            <UButton type="submit" label="Sign in" block :loading="form.processing" />
        </form>
    </AdminAuthLayout>
</template>
