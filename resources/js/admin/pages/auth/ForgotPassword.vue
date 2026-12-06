<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import AdminAuthLayout from '@/admin/layouts/AdminAuthLayout.vue';

const form = useForm({ email: '' });
</script>

<template>
    <AdminAuthLayout title="Reset your password" description="We'll email you a link to choose a new one.">
        <form class="space-y-4" @submit.prevent="form.post('/forgot-password')">
            <UFormField label="Email" name="email" :error="form.errors.email">
                <UInput v-model="form.email" type="email" autocomplete="username" class="w-full" required autofocus />
            </UFormField>

            <UButton type="submit" label="Email reset link" block :loading="form.processing" />
            <UButton label="Back to sign in" color="neutral" variant="ghost" block to="/login" />
        </form>
    </AdminAuthLayout>
</template>
