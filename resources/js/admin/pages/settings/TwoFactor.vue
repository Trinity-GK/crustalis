<script setup lang="ts">
import PageMeta from '@/admin/components/PageMeta.vue';
import { useForm } from '@inertiajs/vue3';
import { useI18n } from '@/shared/i18n';

const props = defineProps<{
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

const { t } = useI18n();
const toast = useToast();

async function copyCodes(): Promise<void> {
    await navigator.clipboard.writeText((props.recoveryCodes ?? []).join('\n'));
    toast.add({ title: t('Recovery codes copied.'), icon: 'i-lucide-clipboard-check', color: 'success' });
}

// A text file made here in the browser: the codes never travel again.
function downloadCodes(): void {
    const file = new Blob([`${(props.recoveryCodes ?? []).join('\n')}\n`], { type: 'text/plain' });
    const link = document.createElement('a');
    link.href = URL.createObjectURL(file);
    link.download = `recovery-codes-${window.location.hostname}.txt`;
    link.click();
    URL.revokeObjectURL(link.href);
}
</script>

<template>
    <PageMeta
        :title="t('Two-factor authentication')"
        :description="t('Staff accounts need a 6-digit code from an authenticator app on every sign-in.')"
    />
    <div class="space-y-6">
        <UAlert
            v-if="recoveryCodes"
            color="warning"
            variant="subtle"
            icon="i-lucide-key-round"
            :title="t('Save these recovery codes now')"
            :description="t('Each one signs you in once if you lose your phone. They won\'t be shown again.')"
        >
            <template #description>
                <p>{{ t("Each one signs you in once if you lose your phone. They won't be shown again.") }}</p>
                <ul class="mt-3 grid grid-cols-2 gap-x-6 gap-y-1 font-mono text-sm">
                    <li v-for="code in recoveryCodes" :key="code">{{ code }}</li>
                </ul>
                <div class="mt-3 flex gap-2">
                    <UButton
                        :label="t('Copy')"
                        icon="i-lucide-clipboard"
                        size="xs"
                        color="neutral"
                        variant="outline"
                        @click="copyCodes"
                    />
                    <UButton
                        :label="t('Download')"
                        icon="i-lucide-download"
                        size="xs"
                        color="neutral"
                        variant="outline"
                        @click="downloadCodes"
                    />
                </div>
            </template>
        </UAlert>

        <template v-if="enabled">
            <div class="flex items-center gap-3">
                <UBadge color="success" variant="subtle" icon="i-lucide-shield-check" :label="t('On')" />
                <span class="text-sm text-muted">{{
                    t(':count recovery codes left', { count: recoveryCodesLeft ?? 0 })
                }}</span>
            </div>

            <UCard>
                <template #header>
                    <p class="font-medium text-highlighted">{{ t('New recovery codes') }}</p>
                    <p class="text-sm text-muted">{{ t('Replaces all of your current codes.') }}</p>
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
                    <UFormField :label="t('Current password')" :error="regenerate.errors.current_password">
                        <UInput
                            v-model="regenerate.current_password"
                            type="password"
                            autocomplete="current-password"
                            class="w-full"
                        />
                    </UFormField>
                    <UButton
                        type="submit"
                        :label="t('Generate new codes')"
                        color="neutral"
                        variant="outline"
                        :loading="regenerate.processing"
                    />
                </form>
            </UCard>

            <UCard>
                <template #header>
                    <p class="font-medium text-highlighted">{{ t('Turn off two-factor authentication') }}</p>
                    <p class="text-sm text-muted">{{ t("Staff without 2FA can't open the admin panel.") }}</p>
                </template>
                <form
                    class="space-y-3"
                    @submit.prevent="
                        disable.delete('/settings/two-factor', { ...keep, onFinish: () => disable.reset() })
                    "
                >
                    <UFormField :label="t('Current password')" :error="disable.errors.current_password">
                        <UInput
                            v-model="disable.current_password"
                            type="password"
                            autocomplete="current-password"
                            class="w-full"
                        />
                    </UFormField>
                    <UButton type="submit" :label="t('Turn off')" color="error" :loading="disable.processing" />
                </form>
            </UCard>
        </template>

        <UCard v-else-if="setup">
            <template #header>
                <p class="font-medium text-highlighted">{{ t('Scan, then confirm') }}</p>
                <p class="text-sm text-muted">
                    {{
                        t(
                            'Scan the QR code with your authenticator app (or type the setup key), then enter the code it shows.',
                        )
                    }}
                </p>
            </template>
            <div class="space-y-6">
                <div class="flex flex-col items-center gap-4 sm:flex-row sm:items-start">
                    <img
                        :src="setup.qrCode"
                        :alt="t('QR code for your authenticator app')"
                        class="size-44 rounded-md border border-default bg-white p-2"
                    />
                    <div class="text-sm">
                        <p class="text-muted">{{ t('Setup key') }}</p>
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
                    <UFormField :label="t('Code from your app')" :error="confirm.errors.code">
                        <UInput
                            v-model="confirm.code"
                            inputmode="numeric"
                            maxlength="7"
                            autocomplete="one-time-code"
                            class="w-48"
                            :ui="{ base: 'font-mono tracking-[0.3em]' }"
                        />
                    </UFormField>
                    <UButton type="submit" :label="t('Turn on')" :loading="confirm.processing" />
                </form>
            </div>
        </UCard>

        <form
            v-else
            class="space-y-3"
            @submit.prevent="start.post('/settings/two-factor', { ...keep, onFinish: () => start.reset() })"
        >
            <UFormField :label="t('Current password')" :error="start.errors.current_password">
                <UInput
                    v-model="start.current_password"
                    type="password"
                    autocomplete="current-password"
                    class="w-full"
                />
            </UFormField>
            <UButton type="submit" :label="t('Set up two-factor authentication')" :loading="start.processing" />
        </form>
    </div>
</template>
