<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';
import GuestLayout from '@/layouts/GuestLayout.vue';
</script>

<template>
    <GuestLayout title="Forgot your password?">
        <p class="mb-4 text-sm text-zinc-600">Enter your email and we'll send you a link to choose a new password.</p>

        <Form action="/forgot-password" method="post" class="space-y-4" #default="{ errors, processing }">
            <div>
                <label for="email" class="label">Email</label>
                <input id="email" name="email" type="email" class="input" autocomplete="username" required autofocus />
                <p v-if="errors.email" class="error">{{ errors.email }}</p>
            </div>

            <button type="submit" class="btn w-full" :disabled="processing">Email reset link</button>

            <p class="text-center text-sm">
                <Link href="/login" class="text-indigo-600 hover:underline">Back to log in</Link>
            </p>
        </Form>
    </GuestLayout>
</template>
