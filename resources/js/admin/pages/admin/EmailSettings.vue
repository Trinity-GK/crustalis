<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import { computed } from 'vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import { useI18n } from '@/shared/i18n';

// Admin → Settings → Email: the provider every email goes through (src/support/mail_providers.rs).
// Without one, email goes out as the server's .env says.
interface MailSetting {
    provider: string;
    from_address: string;
    from_name: string;
    domain: string;
    region: string;
    host: string;
    port: number;
    encryption: string;
    username: string;
}

const props = defineProps<{
    setting: MailSetting | null;
    hasSecret: boolean;
    providers: { value: string; label: string }[];
    envMailer: string | null;
    envFrom: string;
    errors?: Record<string, string>;
}>();

const { t } = useI18n();

const form = useForm('put', '/admin/settings/email', {
    provider: props.setting?.provider ?? 'resend',
    from_address: props.setting?.from_address ?? '',
    from_name: props.setting?.from_name ?? '',
    domain: props.setting?.domain ?? '',
    region: props.setting?.region || 'us',
    host: props.setting?.host ?? '',
    port: props.setting?.port || 587,
    encryption: props.setting?.encryption || 'starttls',
    username: props.setting?.username ?? '',
    secret: '',
});

const test = useForm({});
const testing = computed(() => test.processing);

// Each provider's key comes from a different place in its dashboard.
const keyHelp = computed(
    () =>
        ({
            resend: t('Resend → API Keys. A key with "Sending access" is enough.'),
            postmark: t('Postmark → your server → API Tokens: the Server API token.'),
            mailgun: t('Mailgun → Sending → Domain settings → Sending API keys.'),
            sendgrid: t('SendGrid → Settings → API Keys, with "Mail Send" access.'),
            brevo: t('Brevo → SMTP & API → API Keys.'),
        })[form.provider] ?? '',
);

const keepsSecret = computed(() => props.hasSecret && props.setting?.provider === form.provider);
const isSmtp = computed(() => form.provider === 'smtp');

const regionItems = computed(() => [
    { value: 'us', label: t('US') },
    { value: 'eu', label: t('EU') },
]);
const encryptionItems = computed(() => [
    { value: 'starttls', label: t('STARTTLS (usually port 587)') },
    { value: 'tls', label: t('TLS from the start (usually port 465)') },
]);

function save(): void {
    form.submit({ preserveScroll: true, onSuccess: () => form.reset('secret') });
}

function sendTest(): void {
    test.post('/admin/settings/email/test', { preserveScroll: true });
}

function useServerSettings(): void {
    if (window.confirm(t("Stop using this provider? Email then goes out as the server's settings (.env) say."))) {
        router.delete('/admin/settings/email', { preserveScroll: true });
    }
}

useUnsavedChanges(form);
</script>

<template>
    <PageMeta :title="t('Email delivery')" />

    <div class="max-w-2xl space-y-6">
        <UAlert
            v-if="!setting"
            color="neutral"
            variant="subtle"
            icon="i-lucide-info"
            :title="t('Email goes out as the server\'s settings say')"
            :description="
                envMailer === 'log'
                    ? t('Right now emails are only written to the log, not sent. Choose a provider below to send them.')
                    : t('The server uses :mailer, from :from. Choose a provider below to manage it here instead.', {
                          mailer: envMailer ?? '?',
                          from: envFrom,
                      })
            "
        />

        <form class="space-y-5" @submit.prevent="save">
            <UFormField :label="t('Provider')" name="provider" required :error="form.errors.provider">
                <USelect v-model="form.provider" :items="providers" class="w-full" />
            </UFormField>

            <template v-if="!isSmtp">
                <UFormField
                    :label="t('API key')"
                    name="secret"
                    :required="!keepsSecret"
                    :help="keepsSecret ? t('Saved. Leave empty to keep it.') : keyHelp"
                    :error="form.errors.secret"
                >
                    <UInput
                        v-model="form.secret"
                        type="password"
                        autocomplete="off"
                        class="w-full font-mono"
                        :placeholder="keepsSecret ? '••••••••' : ''"
                    />
                </UFormField>

                <template v-if="form.provider === 'mailgun'">
                    <UFormField :label="t('Sending domain')" name="domain" required :error="form.errors.domain">
                        <UInput v-model="form.domain" class="w-full" placeholder="mg.example.com" />
                    </UFormField>
                    <UFormField :label="t('Region')" name="region" :error="form.errors.region">
                        <URadioGroup v-model="form.region" :items="regionItems" orientation="horizontal" />
                    </UFormField>
                </template>
            </template>

            <template v-else>
                <div class="grid gap-4 sm:grid-cols-[1fr_8rem]">
                    <UFormField :label="t('Server')" name="host" required :error="form.errors.host">
                        <UInput v-model="form.host" class="w-full" placeholder="smtp.example.com" />
                    </UFormField>
                    <UFormField :label="t('Port')" name="port" required :error="form.errors.port">
                        <UInput v-model.number="form.port" type="number" class="w-full" />
                    </UFormField>
                </div>
                <UFormField :label="t('Encryption')" name="encryption" :error="form.errors.encryption">
                    <URadioGroup v-model="form.encryption" :items="encryptionItems" />
                </UFormField>
                <UFormField :label="t('User name')" name="username" :error="form.errors.username">
                    <UInput v-model="form.username" autocomplete="off" class="w-full" />
                </UFormField>
                <UFormField
                    :label="t('Password')"
                    name="secret"
                    :help="keepsSecret ? t('Saved. Leave empty to keep it.') : ''"
                    :error="form.errors.secret"
                >
                    <UInput
                        v-model="form.secret"
                        type="password"
                        autocomplete="new-password"
                        class="w-full"
                        :placeholder="keepsSecret ? '••••••••' : ''"
                    />
                </UFormField>
            </template>

            <div class="grid gap-4 sm:grid-cols-2">
                <UFormField
                    :label="t('From address')"
                    name="from_address"
                    :help="t('Leave empty for :from.', { from: envFrom })"
                    :error="form.errors.from_address"
                >
                    <UInput v-model="form.from_address" type="email" class="w-full" />
                </UFormField>
                <UFormField :label="t('From name')" name="from_name" :error="form.errors.from_name">
                    <UInput v-model="form.from_name" class="w-full" />
                </UFormField>
            </div>
            <p class="text-sm text-muted">
                {{ t('The provider must allow sending from this address: verify its domain there first.') }}
            </p>

            <div class="flex flex-wrap gap-2">
                <UButton type="submit" :label="t('Save settings')" :loading="form.processing" />
                <UButton
                    v-if="setting"
                    :label="t('Use the server\'s settings')"
                    color="neutral"
                    variant="ghost"
                    @click="useServerSettings"
                />
            </div>
        </form>

        <USeparator />

        <div class="space-y-2">
            <h2 class="font-semibold">{{ t('Send a test email') }}</h2>
            <p class="text-sm text-muted">
                {{ t('Sends a short email to your own address with the saved settings.') }}
            </p>
            <UAlert
                v-if="errors?.test"
                color="error"
                variant="subtle"
                icon="i-lucide-circle-alert"
                :description="errors.test"
            />
            <UButton
                :label="t('Send test email')"
                icon="i-lucide-send"
                color="neutral"
                variant="outline"
                :loading="testing"
                :disabled="form.isDirty"
                @click="sendTest"
            />
        </div>
    </div>
</template>
