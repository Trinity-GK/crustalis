<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import { computed, onMounted, ref, watch } from 'vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import { useI18n } from '@/shared/i18n';

// Admin → Settings → Email: the provider every email goes through (src/support/mail_providers.rs),
// and the backups tried in order when it can't send. Without one, email goes out as the server's
// .env says. One form edits the provider of the chosen tab.
interface MailSetting {
    id: number;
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

interface Backup {
    setting: MailSetting;
    hasSecret: boolean;
}

const props = defineProps<{
    setting: MailSetting | null;
    hasSecret: boolean;
    backups: Backup[];
    maxBackups: number;
    providers: { value: string; label: string }[];
    envMailer: string | null;
    envFrom: string;
    errors?: Record<string, string>;
}>();

const { t } = useI18n();

// `main`, a backup's id, or `new` for a backup being added.
const tab = ref<string>('main');

const chosen = computed<{ setting: MailSetting | null; hasSecret: boolean }>(() => {
    if (tab.value === 'main') return { setting: props.setting, hasSecret: props.hasSecret };
    return (
        props.backups.find((backup) => String(backup.setting.id) === tab.value) ?? { setting: null, hasSecret: false }
    );
});

function valuesOf(setting: MailSetting | null) {
    return {
        provider: setting?.provider ?? 'resend',
        from_address: setting?.from_address ?? '',
        from_name: setting?.from_name ?? '',
        domain: setting?.domain ?? '',
        region: setting?.region || 'us',
        host: setting?.host ?? '',
        port: setting?.port || 587,
        encryption: setting?.encryption || 'starttls',
        username: setting?.username ?? '',
        secret: '',
    };
}

const form = useForm(valuesOf(props.setting));

const tabs = computed(() => [
    { label: t('Main provider'), value: 'main' },
    ...props.backups.map((backup, index) => ({
        label: t('Backup :number', { number: String(index + 1) }),
        value: String(backup.setting.id),
    })),
    ...(props.setting && props.backups.length < props.maxBackups
        ? [{ label: t('Add a backup'), value: 'new', icon: 'i-lucide-plus' }]
        : []),
]);

// Switching tabs loads that provider into the form, after asking about unsaved changes.
watch(tab, (next, previous) => {
    if (form.isDirty && !window.confirm(t('You have unsaved changes. Leave this page anyway?'))) {
        tab.value = previous;
        return;
    }
    form.defaults(valuesOf(chosen.value.setting));
    form.reset();
    form.clearErrors();
});

const test = useForm<{ provider: number | null }>({ provider: null });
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

const keepsSecret = computed(() => chosen.value.hasSecret && chosen.value.setting?.provider === form.provider);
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
    const options = { preserveScroll: true, onSuccess: () => form.reset('secret') };
    if (tab.value === 'main') form.put('/admin/settings/email', options);
    else if (tab.value === 'new')
        form.post('/admin/settings/email/backups', {
            preserveScroll: true,
            onSuccess: () => {
                form.reset('secret');
                form.defaults();
                const added = props.backups.at(-1);
                if (added) tab.value = String(added.setting.id);
            },
        });
    else form.put(`/admin/settings/email/backups/${tab.value}`, options);
}

function sendTest(): void {
    test.provider = chosen.value.setting?.id ?? null;
    test.post('/admin/settings/email/test', { preserveScroll: true });
}

function remove(): void {
    if (tab.value === 'main') {
        const question = props.backups.length
            ? t('Stop using this provider? The first backup takes its place.')
            : t("Stop using this provider? Email then goes out as the server's settings (.env) say.");
        if (window.confirm(question)) router.delete('/admin/settings/email', { preserveScroll: true });
        return;
    }
    if (window.confirm(t('Remove this backup provider?'))) {
        router.delete(`/admin/settings/email/backups/${tab.value}`, {
            preserveScroll: true,
            onSuccess: () => {
                form.defaults(valuesOf(props.setting));
                form.reset();
                tab.value = 'main';
            },
        });
    }
}

useUnsavedChanges(form);

// The sender domain's SPF, DKIM and DMARC (src/support/sender_domains.rs), looked up when a saved
// provider is shown and on "Check again".
interface DnsRecord {
    status: 'found' | 'missing' | 'unknown';
    names: string[];
    value: string | null;
}
interface DomainCheck {
    domain: string;
    spf: DnsRecord;
    dkim: DnsRecord;
    dmarc: DnsRecord;
}

const domainCheck = ref<DomainCheck | null>(null);
const checkingDomain = ref(false);

async function checkDomain(): Promise<void> {
    if (tab.value === 'new') return;
    checkingDomain.value = true;
    const id = chosen.value.setting?.id;
    try {
        const response = await fetch(`/admin/settings/email/domain-check${id ? `?provider=${id}` : ''}`, {
            headers: { accept: 'application/json' },
            credentials: 'same-origin',
        });
        domainCheck.value = response.ok ? ((await response.json()) as DomainCheck | null) : null;
    } catch {
        domainCheck.value = null;
    } finally {
        checkingDomain.value = false;
    }
}

onMounted(checkDomain);
watch(tab, () => {
    domainCheck.value = null;
    void checkDomain();
});

const domainRows = computed(() => {
    const check = domainCheck.value;
    if (!check) return [];
    return [
        {
            key: 'spf',
            label: 'SPF',
            record: check.spf,
            advice: t(
                'Lists the servers that may send for the domain. Some providers check it on their own return-path domain, so follow what the provider asks for.',
            ),
        },
        {
            key: 'dkim',
            label: 'DKIM',
            record: check.dkim,
            advice: t('Signs each email. Add the records the provider shows when you verify the domain there.'),
        },
        {
            key: 'dmarc',
            label: 'DMARC',
            record: check.dmarc,
            advice: t('Gmail and Yahoo require it of bulk senders. Start with v=DMARC1; p=none; at :name.', {
                name: `_dmarc.${check.domain}`,
            }),
        },
    ];
});

function statusLabel(status: DnsRecord['status']): string {
    return { found: t('Found'), missing: t('Missing'), unknown: t("Couldn't tell") }[status];
}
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

        <div v-if="setting" class="space-y-3">
            <p class="text-sm text-muted">
                {{
                    t(
                        "Backups take over at once when the main provider can't send: a sending limit, an outage or a rejected key. It gets email again after five minutes.",
                    )
                }}
            </p>
            <UTabs v-model="tab" :items="tabs" :content="false" />
        </div>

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
                <UButton
                    type="submit"
                    :label="tab === 'new' ? t('Add backup') : t('Save settings')"
                    :loading="form.processing"
                />
                <UButton
                    v-if="chosen.setting && (tab !== 'main' || setting)"
                    :label="
                        tab !== 'main'
                            ? t('Remove backup')
                            : backups.length
                              ? t('Remove provider')
                              : t('Use the server\'s settings')
                    "
                    color="neutral"
                    variant="ghost"
                    @click="remove"
                />
            </div>
        </form>

        <USeparator />

        <div v-if="tab !== 'new'" class="space-y-3">
            <div class="flex flex-wrap items-center justify-between gap-2">
                <h2 class="font-semibold">
                    {{ domainCheck ? t('Sender domain :domain', { domain: domainCheck.domain }) : t('Sender domain') }}
                </h2>
                <UButton
                    :label="t('Check again')"
                    icon="i-lucide-refresh-cw"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    :loading="checkingDomain"
                    @click="checkDomain"
                />
            </div>
            <p v-if="!domainCheck && !checkingDomain" class="text-sm text-muted">
                {{ t("The sender address has no domain to check, or the check couldn't run.") }}
            </p>
            <ul v-else-if="domainCheck" class="space-y-3">
                <li v-for="row in domainRows" :key="row.key" class="flex gap-3">
                    <UBadge
                        :color="
                            row.record.status === 'found'
                                ? 'success'
                                : row.record.status === 'missing'
                                  ? 'warning'
                                  : 'neutral'
                        "
                        variant="subtle"
                        class="h-fit shrink-0"
                        :label="`${row.label}: ${statusLabel(row.record.status)}`"
                    />
                    <div class="min-w-0 text-sm">
                        <p v-if="row.record.value" class="truncate font-mono text-xs" :title="row.record.value">
                            {{ row.record.value }}
                        </p>
                        <p class="text-muted">{{ row.advice }}</p>
                    </div>
                </li>
            </ul>
        </div>

        <USeparator v-if="tab !== 'new'" />

        <div v-if="tab !== 'new'" class="space-y-2">
            <h2 class="font-semibold">{{ t('Send a test email') }}</h2>
            <p class="text-sm text-muted">
                {{
                    t('Sends a short email to :email with the saved settings.', {
                        email: $page.props.auth.user?.email ?? '',
                    })
                }}
            </p>
            <p v-if="form.isDirty" class="text-sm text-warning">
                {{ t('Save your changes first: the test uses the saved settings.') }}
            </p>
            <!-- The email module receives bounce reports; only shown where it's installed and switched on. -->
            <p v-if="($page.props.modules.email as { enabled?: boolean } | undefined)?.enabled" class="text-sm">
                {{ t('Next, let your provider tell the site about bounces and spam complaints:') }}
                <ULink to="/admin/email/bounces" class="text-primary hover:underline">{{ t('Bounces') }}</ULink>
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
