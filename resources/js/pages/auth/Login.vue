<script setup lang="ts">
import { Form, Link, usePage } from '@inertiajs/vue3';
import GuestLayout from '@/layouts/GuestLayout.vue';

const page = usePage();
</script>

<template>
    <GuestLayout title="Log in">
        <Form
            action="/login"
            method="post"
            :reset-on-error="['password']"
            class="space-y-4"
            #default="{ errors, processing }"
        >
            <div>
                <label for="email" class="label">Email</label>
                <input id="email" name="email" type="email" class="input" autocomplete="username" required autofocus />
                <p v-if="errors.email" class="error">{{ errors.email }}</p>
            </div>

            <div>
                <div class="flex items-center justify-between">
                    <label for="password" class="label">Password</label>
                    <Link href="/forgot-password" class="mb-1 text-sm text-indigo-600 hover:underline"
                        >Forgot password?</Link
                    >
                </div>
                <input
                    id="password"
                    name="password"
                    type="password"
                    class="input"
                    autocomplete="current-password"
                    required
                />
                <p v-if="errors.password" class="error">{{ errors.password }}</p>
            </div>

            <label class="flex items-center gap-2 text-sm text-zinc-700">
                <input type="checkbox" name="remember" value="1" class="rounded border-zinc-300" />
                Remember me
            </label>

            <button type="submit" class="btn w-full" :disabled="processing">Log in</button>

            <p v-if="page.props.canRegister" class="text-center text-sm text-zinc-600">
                No account?
                <Link href="/register" class="text-indigo-600 hover:underline">Register</Link>
            </p>
        </Form>
    </GuestLayout>
</template>
