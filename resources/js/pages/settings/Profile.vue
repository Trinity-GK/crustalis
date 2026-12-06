<script setup lang="ts">
import { Form } from '@inertiajs/vue3';
import AppLayout from '@/layouts/AppLayout.vue';
import type { User } from '@/types';

defineProps<{ user: User }>();
</script>

<template>
    <AppLayout title="Profile">
        <div class="card mx-auto max-w-xl">
            <h1 class="mb-6 text-xl font-semibold">Profile</h1>

            <Form
                action="/settings/profile"
                method="put"
                :reset-on-success="['current_password']"
                :reset-on-error="['current_password']"
                class="space-y-4"
                #default="{ errors, processing }"
            >
                <div>
                    <label for="name" class="label">Name</label>
                    <input
                        id="name"
                        name="name"
                        class="input"
                        :value="user.name"
                        autocomplete="name"
                        maxlength="255"
                        required
                    />
                    <p v-if="errors.name" class="error">{{ errors.name }}</p>
                </div>

                <div>
                    <label for="email" class="label">Email</label>
                    <input
                        id="email"
                        name="email"
                        type="email"
                        class="input"
                        :value="user.email"
                        autocomplete="username"
                        maxlength="255"
                        required
                    />
                    <p v-if="errors.email" class="error">{{ errors.email }}</p>
                </div>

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
                    <p class="mt-1 text-xs text-zinc-500">Required to confirm changes to your account.</p>
                    <p v-if="errors.current_password" class="error">{{ errors.current_password }}</p>
                </div>

                <button type="submit" class="btn" :disabled="processing">Save</button>
            </Form>
        </div>
    </AppLayout>
</template>
