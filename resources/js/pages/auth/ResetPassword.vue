<script setup lang="ts">
import { Form } from '@inertiajs/vue3';
import GuestLayout from '@/layouts/GuestLayout.vue';

defineProps<{ token: string; email: string }>();
</script>

<template>
    <GuestLayout title="Choose a new password">
        <Form
            action="/reset-password"
            method="post"
            :reset-on-error="['password', 'password_confirmation']"
            class="space-y-4"
            #default="{ errors, processing }"
        >
            <input type="hidden" name="token" :value="token" />

            <div>
                <label for="email" class="label">Email</label>
                <input
                    id="email"
                    name="email"
                    type="email"
                    class="input"
                    :value="email"
                    autocomplete="username"
                    readonly
                />
                <p v-if="errors.email" class="error">{{ errors.email }}</p>
            </div>

            <div>
                <label for="password" class="label">New password</label>
                <input
                    id="password"
                    name="password"
                    type="password"
                    class="input"
                    autocomplete="new-password"
                    required
                />
                <p v-if="errors.password" class="error">{{ errors.password }}</p>
            </div>

            <div>
                <label for="password_confirmation" class="label">Confirm new password</label>
                <input
                    id="password_confirmation"
                    name="password_confirmation"
                    type="password"
                    class="input"
                    autocomplete="new-password"
                    required
                />
            </div>

            <button type="submit" class="btn w-full" :disabled="processing">Reset password</button>
        </Form>
    </GuestLayout>
</template>
