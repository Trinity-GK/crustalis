<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import AdminAccountLayout from '@/admin/layouts/AdminAccountLayout.vue';
import type { User } from '@/shared/types';

const props = defineProps<{ user: User }>();

const form = useForm({ name: props.user.name, email: props.user.email, current_password: '' });

function submit(): void {
    form.put('/settings/profile', { preserveScroll: true, onFinish: () => form.reset('current_password') });
}
</script>

<template>
    <AdminAccountLayout title="Profile" description="Your name and the email address you sign in with.">
        <form class="space-y-5" @submit.prevent="submit">
            <UFormField label="Name" name="name" required :error="form.errors.name">
                <UInput v-model="form.name" autocomplete="name" maxlength="255" class="w-full" />
            </UFormField>
            <UFormField label="Email" name="email" required :error="form.errors.email">
                <UInput v-model="form.email" type="email" autocomplete="username" maxlength="255" class="w-full" />
            </UFormField>
            <UFormField
                label="Current password"
                name="current_password"
                required
                help="Required to confirm changes to your account."
                :error="form.errors.current_password"
            >
                <UInput
                    v-model="form.current_password"
                    type="password"
                    autocomplete="current-password"
                    class="w-full"
                />
            </UFormField>
            <UButton type="submit" label="Save changes" :loading="form.processing" />
        </form>
    </AdminAccountLayout>
</template>
