<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import LocalTime from '@/shared/components/LocalTime.vue';
import Placeholders from '@/shared/components/Placeholders.vue';

// Server side: modules/email/src/admin/bounces.rs. For the whole installation, like the mail
// providers: a webhook for the main provider and each backup that reports bounces. Secrets are
// never sent back, so their fields start empty and empty keeps them.
const props = defineProps<{
    webhooks: { provider: string; main: boolean; url: string; hasSecret: boolean }[];
    usesSmtp: boolean;
    settings: {
        mailboxHost: string;
        mailboxPort: number;
        mailboxUsername: string;
        hasPassword: boolean;
        checkedAt: string | null;
        error: string | null;
    };
}>();

const { t } = useI18n();

const form = useForm({
    webhook_secrets: Object.fromEntries(props.webhooks.map((webhook) => [webhook.provider, ''])) as Record<
        string,
        string
    >,
    remove_secrets: [] as string[],
    mailbox_host: props.settings.mailboxHost,
    mailbox_port: props.settings.mailboxPort,
    mailbox_username: props.settings.mailboxUsername,
    mailbox_password: '',
});

const names: Record<string, string> = {
    resend: 'Resend',
    postmark: 'Postmark',
    mailgun: 'Mailgun',
    sendgrid: 'SendGrid',
    brevo: 'Brevo',
};

function removing(provider: string): boolean {
    return form.remove_secrets.includes(provider);
}

function toggleRemoving(provider: string, on: boolean | 'indeterminate'): void {
    form.remove_secrets = form.remove_secrets.filter((name) => name !== provider);
    if (on === true) {
        form.remove_secrets.push(provider);
    }
}

// What each provider calls the secret, and where it's found.
const secretHelp: Record<string, string> = {
    resend: 'The signing secret (whsec_…) of the webhook in Resend, for email.bounced and email.complained.',
    postmark:
        'A password you choose; in Postmark, add the webhook with Basic auth, any user name and this password, for bounces and spam complaints.',
    mailgun:
        'The HTTP webhook signing key under Sending → Webhooks in Mailgun, for permanent and temporary failures and complaints.',
    sendgrid: 'The verification key of the signed Event Webhook in SendGrid, for bounce and spam report events.',
    brevo: 'A token you choose; in Brevo, add the webhook with it as a Bearer token, for hard and soft bounces and spam.',
};

const toast = useToast();

async function copy(url: string): Promise<void> {
    await navigator.clipboard.writeText(url);
    toast.add({ title: t('Address copied.'), icon: 'i-lucide-clipboard-check', color: 'success' });
}

function save(): void {
    form.put(route('email.admin.bounces.update'), {
        preserveScroll: true,
        onSuccess: () => form.reset('webhook_secrets', 'mailbox_password', 'remove_secrets'),
    });
}
</script>

<template>
    <PageMeta :title="t('Bounces')" />

    <form class="grid max-w-3xl gap-6" @submit.prevent="save">
        <div class="space-y-2 text-sm text-muted">
            <p>
                {{
                    t(
                        'When an email can’t be delivered or is marked as spam, your mail provider can tell the site, which then stops emailing that address. Without this, the site keeps sending to dead addresses, and providers start treating its mail as spam.',
                    )
                }}
            </p>
            <p>
                {{
                    t(
                        'A hard bounce or a spam complaint takes an address off every email; soft bounces do once they repeat (Admin → Settings → Email). These settings are for every site, like the mail provider.',
                    )
                }}
            </p>
        </div>

        <UCard v-for="webhook in webhooks" :key="webhook.provider">
            <p class="mb-1 font-medium">
                {{
                    webhook.main
                        ? t('Webhook for :provider (main provider)', { provider: names[webhook.provider] })
                        : t('Webhook for :provider (backup)', { provider: names[webhook.provider] })
                }}
            </p>
            <p class="mb-3 text-sm text-muted">{{ t('Add this address in your provider’s webhook settings:') }}</p>
            <div class="mb-4 flex items-center gap-2">
                <code class="block min-w-0 flex-1 overflow-x-auto rounded bg-elevated p-2 text-sm">{{
                    webhook.url
                }}</code>
                <UButton
                    icon="i-lucide-clipboard"
                    color="neutral"
                    variant="outline"
                    :aria-label="t('Copy')"
                    @click="copy(webhook.url)"
                />
            </div>
            <UFormField
                :label="t('Secret')"
                :help="t(secretHelp[webhook.provider] ?? '')"
                :error="form.errors.webhook_secrets"
            >
                <UInput
                    v-model="form.webhook_secrets[webhook.provider]"
                    type="password"
                    autocomplete="off"
                    :placeholder="webhook.hasSecret ? t('Saved; type to replace it') : ''"
                    class="w-full"
                />
            </UFormField>
            <UCheckbox
                v-if="webhook.hasSecret"
                :model-value="removing(webhook.provider)"
                :label="t('Remove the secret and stop accepting reports')"
                class="mt-3"
                @update:model-value="toggleRemoving(webhook.provider, $event)"
            />
        </UCard>

        <UCard>
            <p class="mb-1 font-medium">{{ t('Bounce mailbox') }}</p>
            <p class="mb-3 text-sm text-muted">
                {{
                    usesSmtp
                        ? t(
                              'Email goes out over SMTP, which has no webhooks. Have bounce reports delivered to a mailbox, and the site reads it every 10 minutes over IMAP with TLS. Without one, bounces aren’t seen.',
                          )
                        : t(
                              'Only needed for email sent over SMTP. Your providers report bounces through their webhooks.',
                          )
                }}
            </p>
            <div class="grid gap-4 sm:grid-cols-[1fr_8rem]">
                <UFormField :label="t('IMAP server')" :error="form.errors.mailbox_host">
                    <UInput v-model="form.mailbox_host" placeholder="imap.example.com" class="w-full" />
                </UFormField>
                <UFormField :label="t('Port')" :error="form.errors.mailbox_port">
                    <UInput v-model="form.mailbox_port" type="number" class="w-full" />
                </UFormField>
                <UFormField :label="t('User name')" :error="form.errors.mailbox_username">
                    <UInput v-model="form.mailbox_username" autocomplete="off" class="w-full" />
                </UFormField>
                <UFormField :label="t('Password')" :error="form.errors.mailbox_password">
                    <UInput
                        v-model="form.mailbox_password"
                        type="password"
                        autocomplete="off"
                        :placeholder="settings.hasPassword ? t('Saved; type to replace it') : ''"
                        class="w-full"
                    />
                </UFormField>
            </div>
            <p v-if="settings.checkedAt" class="mt-3 text-sm text-muted">
                <Placeholders :text="t('Last checked :when.')">
                    <template #when><LocalTime :value="settings.checkedAt" /></template>
                </Placeholders>
            </p>
            <UAlert
                v-if="settings.error"
                class="mt-3"
                color="error"
                variant="subtle"
                :title="t('The last check failed')"
                :description="settings.error"
            />
        </UCard>

        <div>
            <UButton type="submit" :label="t('Save')" :loading="form.processing" />
        </div>
    </form>
</template>
