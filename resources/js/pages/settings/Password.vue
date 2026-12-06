<script setup lang="ts">
import { Form } from '@inertiajs/vue3';
import AppLayout from '@/layouts/AppLayout.vue';
</script>

<template>
    <AppLayout title="Change password">
        <div class="card mx-auto max-w-xl">
            <h1 class="mb-6 text-xl font-semibold">Change password</h1>

            <Form
                action="/settings/password"
                method="put"
                reset-on-success
                :reset-on-error="['current_password', 'password', 'password_confirmation']"
                class="space-y-4"
                #default="{ errors, processing }"
            >
                <div>
                    <label for="current_password" class="label">Current password</label>
                    <input
                        id="current_password"
                        name="current_password"
                        type="password"
                        class="input"
                        autocomplete="current-password"
                        required
                    />
                    <p v-if="errors.current_password" class="error">{{ errors.current_password }}</p>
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
                    <p class="mt-1 text-xs text-zinc-500">
                        At least 12 characters, with upper and lower case letters and a number.
                    </p>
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

                <button type="submit" class="btn" :disabled="processing">Update password</button>
            </Form>
        </div>
    </AppLayout>
</template>
