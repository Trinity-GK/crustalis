<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { ref } from 'vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';

// Server side: modules/sms/src/admin/phone.rs and phone_verification.rs. Anyone with admin access
// adds their own number here, for notices by text (chosen under Admin → Notifications).
defineProps<{ phone: { number: string; verified: boolean } | null }>();

const { t } = useI18n();

const numberForm = useForm({ number: '' });
const codeForm = useForm({ code: '' });
const removeForm = useForm({});
const confirming = ref(false);

function save(): void {
    numberForm.put('/admin/sms/phone', { preserveScroll: true, onSuccess: () => numberForm.reset() });
}

function check(): void {
    codeForm.post('/admin/sms/phone/verification', { preserveScroll: true, onSuccess: () => codeForm.reset() });
}

function remove(): void {
    removeForm.delete('/admin/sms/phone', { onFinish: () => (confirming.value = false) });
}
</script>

<template>
    <PageMeta :title="t('Your phone number')" />

    <div class="grid max-w-2xl gap-6">
        <p class="text-sm text-muted">
            {{
                t(
                    'Get the notices you choose under Text message on your notifications page. Your number is used for nothing else, and never for signing in.',
                )
            }}
        </p>

        <UCard v-if="phone">
            <div class="flex flex-wrap items-center justify-between gap-2">
                <p>
                    <span class="font-mono">{{ phone.number }}</span>
                    <UBadge v-if="phone.verified" class="ms-2" color="success" variant="subtle">{{
                        t('Checked')
                    }}</UBadge>
                    <UBadge v-else class="ms-2" color="warning" variant="subtle">{{
                        t('Waiting for the code')
                    }}</UBadge>
                </p>
                <UModal
                    v-model:open="confirming"
                    :title="t('Remove your phone number?')"
                    :description="t('No more notices will come by text.')"
                >
                    <UButton :label="t('Remove')" size="sm" color="neutral" variant="outline" />
                    <template #footer>
                        <div class="flex w-full justify-end gap-2">
                            <UButton
                                :label="t('Cancel')"
                                color="neutral"
                                variant="outline"
                                @click="confirming = false"
                            />
                            <UButton
                                :label="t('Remove')"
                                color="error"
                                :loading="removeForm.processing"
                                @click="remove"
                            />
                        </div>
                    </template>
                </UModal>
            </div>

            <form v-if="!phone.verified" class="mt-4 flex items-start gap-2" @submit.prevent="check">
                <UFormField :label="t('Code from the text')" name="code" :error="codeForm.errors.code">
                    <UInput
                        v-model="codeForm.code"
                        inputmode="numeric"
                        autocomplete="one-time-code"
                        maxlength="10"
                        class="w-40 font-mono"
                    />
                </UFormField>
                <UButton
                    type="submit"
                    class="mt-6"
                    :label="t('Check')"
                    :loading="codeForm.processing"
                    :disabled="!codeForm.code"
                />
            </form>
        </UCard>

        <form class="flex items-start gap-2" @submit.prevent="save">
            <UFormField
                :label="phone ? t('A different number') : t('Phone number')"
                name="number"
                :help="t('With its country code, such as +31 6 1234 5678. We text it a code.')"
                :error="numberForm.errors.number"
                class="flex-1"
            >
                <UInput
                    v-model="numberForm.number"
                    type="tel"
                    autocomplete="tel"
                    maxlength="30"
                    class="w-full font-mono"
                />
            </UFormField>
            <UButton
                type="submit"
                class="mt-6"
                :label="t('Send a code')"
                :loading="numberForm.processing"
                :disabled="!numberForm.number"
            />
        </form>
    </div>
</template>
