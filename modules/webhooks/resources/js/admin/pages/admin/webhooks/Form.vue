<script setup lang="ts">
import { ref } from 'vue';
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import { router, useForm } from '@inertiajs/vue3';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { Webhook } from '@/shared/types';

const props = defineProps<{ webhook: Webhook | null; secret: string | null }>();

const { t } = useI18n();
const toast = useToast();

// Kept out of the template: a `//` in a template attribute trips up vue-tsc.
const addressHelp = t('An https:// address on the internet. Private networks and this server are refused.');
const addressPlaceholder = 'https://';

// Precognition: the address is checked live by the same Rust rule as the save (https, public).
const form = useForm(
    props.webhook ? 'put' : 'post',
    props.webhook ? `/admin/webhooks/${props.webhook.id}` : '/admin/webhooks',
    {
        name: props.webhook?.name ?? '',
        address: props.webhook?.url ?? '',
        active: props.webhook?.active ?? true,
        new_secret: false,
    },
);

function save(): void {
    form.submit({ preserveScroll: true, onSuccess: () => (form.new_secret = false) });
}

// The old secret stops working at once: the receiving end must be given the new one.
const confirmingSecret = ref(false);

function newSecret(): void {
    confirmingSecret.value = false;
    form.new_secret = true;
    save();
}

async function copySecret(): Promise<void> {
    if (!props.secret) {
        return;
    }
    await navigator.clipboard.writeText(props.secret);
    toast.add({ title: t('Secret copied.'), icon: 'i-lucide-clipboard-check', color: 'success' });
}

const pinging = ref(false);

function ping(): void {
    if (props.webhook) {
        router.post(
            route('webhooks.admin.webhook_pings.store', { webhook: props.webhook.id }),
            {},
            {
                preserveScroll: true,
                onStart: () => (pinging.value = true),
                onFinish: () => (pinging.value = false),
            },
        );
    }
}

useUnsavedChanges(form);
</script>

<template>
    <PageMeta :title="webhook ? t('Edit webhook: :name', { name: webhook.name }) : t('New webhook')" />

    <form class="max-w-2xl space-y-5" @submit.prevent="save">
        <UFormField :label="t('Name')" name="name" required :error="form.errors.name">
            <UInput v-model="form.name" class="w-full" maxlength="100" @blur="form.validate('name')" />
        </UFormField>

        <UFormField :label="t('Address')" name="address" required :help="addressHelp" :error="form.errors.address">
            <UInput
                v-model="form.address"
                class="w-full font-mono"
                type="url"
                maxlength="2048"
                :placeholder="addressPlaceholder"
                @blur="form.validate('address')"
            />
        </UFormField>

        <USwitch v-model="form.active" :label="t('Active')" :description="t('Paused webhooks are sent nothing.')" />

        <UFormField
            v-if="secret"
            :label="t('Signing secret')"
            :help="
                t(
                    'Each delivery has an X-CMS-Signature header: t=<time>,v1=<HMAC-SHA256 of “t.body” with this secret>. Check it, and refuse old times.',
                )
            "
        >
            <div class="flex gap-2">
                <UInput :model-value="secret" readonly class="w-full font-mono" />
                <UButton
                    icon="i-lucide-clipboard"
                    color="neutral"
                    variant="outline"
                    :aria-label="t('Copy')"
                    @click="copySecret"
                />
            </div>
        </UFormField>

        <div class="flex flex-wrap gap-2">
            <UButton type="submit" :label="webhook ? t('Save') : t('Add webhook')" :loading="form.processing" />
            <template v-if="webhook">
                <UButton
                    :label="t('Send a test')"
                    icon="i-lucide-send"
                    color="neutral"
                    variant="outline"
                    :disabled="!webhook.active"
                    :loading="pinging"
                    @click="ping"
                />
                <UButton
                    :label="t('New secret')"
                    icon="i-lucide-key-round"
                    color="neutral"
                    variant="outline"
                    :loading="form.processing && form.new_secret"
                    @click="confirmingSecret = true"
                />
            </template>
            <UButton :label="t('Back')" color="neutral" variant="ghost" :to="route('webhooks.admin.webhooks.index')" />
        </div>
    </form>

    <UModal
        v-model:open="confirmingSecret"
        :title="t('Make a new signing secret?')"
        :description="
            t(
                'The current secret stops working at once. Deliveries fail their signature check until the receiving end has the new one.',
            )
        "
    >
        <template #footer>
            <div class="flex w-full justify-end gap-2">
                <UButton :label="t('Cancel')" color="neutral" variant="outline" @click="confirmingSecret = false" />
                <UButton :label="t('Make a new secret')" @click="newSecret" />
            </div>
        </template>
    </UModal>
</template>
