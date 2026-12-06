<script setup lang="ts">
import { Form } from '@inertiajs/vue3';
import AppLayout from '@/layouts/AppLayout.vue';

defineProps<{
    enabled: boolean;
    setup: { qrCode: string; setupKey: string } | null;
    recoveryCodes: string[] | null;
    recoveryCodesLeft: number | null;
}>();
</script>

<template>
    <AppLayout title="Two-factor authentication">
        <div class="card mx-auto max-w-xl space-y-6">
            <div>
                <h1 class="text-xl font-semibold">Two-factor authentication</h1>
                <p class="mt-1 text-sm text-zinc-600">
                    Protect your account with a 6-digit code from an authenticator app, such as 1Password, Google
                    Authenticator or Authy, in addition to your password.
                </p>
            </div>

            <div v-if="recoveryCodes" class="rounded-md border border-amber-200 bg-amber-50 p-4">
                <p class="text-sm font-medium text-amber-900">Save these recovery codes somewhere safe now.</p>
                <p class="mt-1 text-sm text-amber-800">
                    Each code signs you in once if you lose your phone. They won't be shown again.
                </p>
                <ul class="mt-3 grid grid-cols-2 gap-1 font-mono text-sm">
                    <li v-for="code in recoveryCodes" :key="code">{{ code }}</li>
                </ul>
            </div>

            <!-- Enabled -->
            <template v-if="enabled">
                <p class="flex items-center gap-2 text-sm">
                    <span class="inline-block size-2 rounded-full bg-green-500"></span>
                    Two-factor authentication is <strong>on</strong>.
                    <span class="text-zinc-500">{{ recoveryCodesLeft ?? 0 }} recovery codes left.</span>
                </p>

                <Form
                    action="/settings/two-factor/recovery-codes"
                    method="post"
                    reset-on-success
                    :reset-on-error="true"
                    class="space-y-3 border-t border-zinc-200 pt-6"
                    #default="{ errors, processing }"
                >
                    <h2 class="font-medium">New recovery codes</h2>
                    <label for="regen_password" class="label">Current password</label>
                    <input
                        id="regen_password"
                        name="current_password"
                        type="password"
                        class="input"
                        autocomplete="current-password"
                        required
                    />
                    <p v-if="errors.current_password" class="error">{{ errors.current_password }}</p>
                    <button type="submit" class="btn-secondary" :disabled="processing">Generate new codes</button>
                </Form>

                <Form
                    action="/settings/two-factor"
                    method="delete"
                    reset-on-success
                    :reset-on-error="true"
                    class="space-y-3 border-t border-zinc-200 pt-6"
                    #default="{ errors, processing }"
                >
                    <h2 class="font-medium">Turn off two-factor authentication</h2>
                    <label for="disable_password" class="label">Current password</label>
                    <input
                        id="disable_password"
                        name="current_password"
                        type="password"
                        class="input"
                        autocomplete="current-password"
                        required
                    />
                    <p v-if="errors.current_password" class="error">{{ errors.current_password }}</p>
                    <button type="submit" class="btn-danger" :disabled="processing">Turn off</button>
                </Form>
            </template>

            <!-- Setup started: scan and confirm -->
            <template v-else-if="setup">
                <ol class="list-decimal space-y-1 pl-5 text-sm text-zinc-700">
                    <li>Scan this QR code with your authenticator app, or type the setup key.</li>
                    <li>Enter the 6-digit code it shows to finish.</li>
                </ol>

                <div class="flex flex-col items-center gap-3 sm:flex-row sm:items-start">
                    <img
                        :src="setup.qrCode"
                        alt="QR code for your authenticator app"
                        class="size-44 rounded border border-zinc-200 bg-white p-2"
                    />
                    <div class="text-sm">
                        <p class="text-zinc-500">Setup key</p>
                        <p class="font-mono break-all select-all">{{ setup.setupKey }}</p>
                    </div>
                </div>

                <Form
                    action="/settings/two-factor/confirmation"
                    method="post"
                    :reset-on-error="true"
                    class="space-y-3"
                    #default="{ errors, processing }"
                >
                    <label for="code" class="label">Code from your app</label>
                    <input
                        id="code"
                        name="code"
                        class="input font-mono tracking-[0.3em] sm:w-48"
                        inputmode="numeric"
                        maxlength="7"
                        autocomplete="one-time-code"
                        required
                    />
                    <p v-if="errors.code" class="error">{{ errors.code }}</p>
                    <button type="submit" class="btn" :disabled="processing">Turn on</button>
                </Form>
            </template>

            <!-- Off -->
            <Form
                v-else
                action="/settings/two-factor"
                method="post"
                :reset-on-error="true"
                reset-on-success
                class="space-y-3"
                #default="{ errors, processing }"
            >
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
                <button type="submit" class="btn" :disabled="processing">Set up two-factor authentication</button>
            </Form>
        </div>
    </AppLayout>
</template>
