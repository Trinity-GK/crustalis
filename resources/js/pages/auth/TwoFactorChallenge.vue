<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';
import { ref } from 'vue';
import GuestLayout from '@/layouts/GuestLayout.vue';

const usingRecoveryCode = ref(false);
</script>

<template>
    <GuestLayout title="Two-factor authentication">
        <p class="mb-4 text-sm text-zinc-600">
            <template v-if="usingRecoveryCode">Enter one of your recovery codes. Each code works once.</template>
            <template v-else>Enter the 6-digit code from your authenticator app.</template>
        </p>

        <Form
            action="/two-factor-challenge"
            method="post"
            :reset-on-error="true"
            class="space-y-4"
            #default="{ errors, processing }"
        >
            <div v-if="!usingRecoveryCode">
                <label for="code" class="label">Code</label>
                <input
                    id="code"
                    name="code"
                    class="input text-center font-mono tracking-[0.5em]"
                    inputmode="numeric"
                    pattern="[0-9 ]*"
                    maxlength="7"
                    autocomplete="one-time-code"
                    required
                    autofocus
                />
                <p v-if="errors.code" class="error">{{ errors.code }}</p>
            </div>

            <div v-else>
                <label for="recovery_code" class="label">Recovery code</label>
                <input
                    id="recovery_code"
                    name="recovery_code"
                    class="input font-mono"
                    autocomplete="off"
                    maxlength="32"
                    required
                    autofocus
                />
                <p v-if="errors.recovery_code" class="error">{{ errors.recovery_code }}</p>
            </div>

            <button type="submit" class="btn w-full" :disabled="processing">Verify</button>

            <div class="flex justify-between text-sm">
                <button
                    type="button"
                    class="text-indigo-600 hover:underline"
                    @click="usingRecoveryCode = !usingRecoveryCode"
                >
                    {{ usingRecoveryCode ? 'Use an authenticator code' : 'Use a recovery code' }}
                </button>
                <Link href="/login" class="text-zinc-500 hover:underline">Start over</Link>
            </div>
        </Form>
    </GuestLayout>
</template>
