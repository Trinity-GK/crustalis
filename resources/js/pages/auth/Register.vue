<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';
import GuestLayout from '@/layouts/GuestLayout.vue';
</script>

<template>
    <GuestLayout title="Create an account">
        <Form
            action="/register"
            method="post"
            :reset-on-error="['password', 'password_confirmation']"
            class="space-y-4"
            #default="{ errors, processing }"
        >
            <div>
                <label for="name" class="label">Name</label>
                <input id="name" name="name" class="input" autocomplete="name" maxlength="255" required autofocus />
                <p v-if="errors.name" class="error">{{ errors.name }}</p>
            </div>

            <div>
                <label for="email" class="label">Email</label>
                <input
                    id="email"
                    name="email"
                    type="email"
                    class="input"
                    autocomplete="username"
                    maxlength="255"
                    required
                />
                <p v-if="errors.email" class="error">{{ errors.email }}</p>
            </div>

            <div>
                <label for="password" class="label">Password</label>
                <input
                    id="password"
                    name="password"
                    type="password"
                    class="input"
                    autocomplete="new-password"
                    minlength="12"
                    required
                />
                <p class="mt-1 text-xs text-zinc-500">
                    At least 12 characters, with upper and lower case letters and a number.
                </p>
                <p v-if="errors.password" class="error">{{ errors.password }}</p>
            </div>

            <div>
                <label for="password_confirmation" class="label">Confirm password</label>
                <input
                    id="password_confirmation"
                    name="password_confirmation"
                    type="password"
                    class="input"
                    autocomplete="new-password"
                    required
                />
            </div>

            <button type="submit" class="btn w-full" :disabled="processing">Create account</button>

            <p class="text-center text-sm text-zinc-600">
                Already registered?
                <Link href="/login" class="text-indigo-600 hover:underline">Log in</Link>
            </p>
        </Form>
    </GuestLayout>
</template>
