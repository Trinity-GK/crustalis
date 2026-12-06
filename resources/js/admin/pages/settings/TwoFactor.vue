<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import AdminAccountLayout from '@/admin/layouts/AdminAccountLayout.vue';

defineProps<{
    enabled: boolean;
    setup: { qrCode: string; setupKey: string } | null;
    recoveryCodes: string[] | null;
    recoveryCodesLeft: number | null;
}>();

const start = useForm({ current_password: '' });
const confirm = useForm({ code: '' });
const regenerate = useForm({ current_password: '' });
const disable = useForm({ current_password: '' });

const keep = { preserveScroll: true };
</script>

<template>
    <AdminAccountLayout
        title="Two-factor authentication"
        description="Staff accounts need a 6-digit code from an authenticator app on every sign-in."
    >
        <div class="space-y-6">
            <UAlert
                v-if="recoveryCodes"
                color="warning"
                variant="subtle"
                icon="i-lucide-key-round"
                title="Save these recovery codes now"
                description="Each one signs you in once if you lose your phone. They won't be shown again."
            >
                <template #description>
                    <p>Each one signs you in once if you lose your phone. They won't be shown again.</p>
                    <ul class="mt-3 grid grid-cols-2 gap-x-6 gap-y-1 font-mono text-sm">
                        <li v-for="code in recoveryCodes" :key="code">{{ code }}</li>
                    </ul>
                </template>
            </UAlert>

            <template v-if="enabled">
                <div class="flex items-center gap-3">
                    <UBadge color="success" variant="subtle" icon="i-lucide-shield-check" label="On" />
                    <span class="text-sm text-muted">{{ recoveryCodesLeft ?? 0 }} recovery codes left</span>
                </div>

                <UCard>
                    <template #header>
                        <p class="font-medium text-highlighted">New recovery codes</p>
                        <p class="text-sm text-muted">Replaces all of your current codes.</p>
                    </template>
                    <form
                        class="space-y-3"
                        @submit.prevent="
                            regenerate.post('/settings/two-factor/recovery-codes', {
                                ...keep,
                                onFinish: () => regenerate.reset(),
                            })
                        "
                    >
                        <UFormField label="Current password" :error="regenerate.errors.current_password">
                            <UInput
                                v-model="regenerate.current_password"
                                type="password"
                                autocomplete="current-password"
                                class="w-full"
                            />
                        </UFormField>
                        <UButton
                            type="submit"
                            label="Generate new codes"
                            color="neutral"
                            variant="outline"
                            :loading="regenerate.processing"
                        />
                    </form>
                </UCard>

                <UCard>
                    <template #header>
                        <p class="font-medium text-highlighted">Turn off two-factor authentication</p>
                        <p class="text-sm text-muted">Staff without 2FA can't open the admin panel.</p>
                    </template>
                    <form
                        class="space-y-3"
                        @submit.prevent="
                            disable.delete('/settings/two-factor', { ...keep, onFinish: () => disable.reset() })
                        "
                    >
                        <UFormField label="Current password" :error="disable.errors.current_password">
                            <UInput
                                v-model="disable.current_password"
                                type="password"
                                autocomplete="current-password"
                                class="w-full"
                            />
                        </UFormField>
                        <UButton type="submit" label="Turn off" color="error" :loading="disable.processing" />
                    </form>
                </UCard>
            </template>

            <UCard v-else-if="setup">
                <template #header>
                    <p class="font-medium text-highlighted">Scan, then confirm</p>
                    <p class="text-sm text-muted">
                        Scan the QR code with your authenticator app (or type the setup key), then enter the code it
                        shows.
                    </p>
                </template>
                <div class="space-y-6">
                    <div class="flex flex-col items-center gap-4 sm:flex-row sm:items-start">
                        <img
                            :src="setup.qrCode"
                            alt="QR code for your authenticator app"
                            class="size-44 rounded-md border border-default bg-white p-2"
                        />
                        <div class="text-sm">
                            <p class="text-muted">Setup key</p>
                            <p class="font-mono break-all select-all">{{ setup.setupKey }}</p>
                        </div>
                    </div>
                    <form
                        class="space-y-3"
                        @submit.prevent="
                            confirm.post('/settings/two-factor/confirmation', {
                                ...keep,
                                onFinish: () => confirm.reset(),
                            })
                        "
                    >
                        <UFormField label="Code from your app" :error="confirm.errors.code">
                            <UInput
                                v-model="confirm.code"
                                inputmode="numeric"
                                maxlength="7"
                                autocomplete="one-time-code"
                                class="w-48"
                                :ui="{ base: 'font-mono tracking-[0.3em]' }"
                            />
                        </UFormField>
                        <UButton type="submit" label="Turn on" :loading="confirm.processing" />
                    </form>
                </div>
            </UCard>

            <form
                v-else
                class="space-y-3"
                @submit.prevent="start.post('/settings/two-factor', { ...keep, onFinish: () => start.reset() })"
            >
                <UFormField label="Current password" :error="start.errors.current_password">
                    <UInput
                        v-model="start.current_password"
                        type="password"
                        autocomplete="current-password"
                        class="w-full"
                    />
                </UFormField>
                <UButton type="submit" label="Set up two-factor authentication" :loading="start.processing" />
            </form>
        </div>
    </AdminAccountLayout>
</template>
