<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import type { TableColumn } from '@nuxt/ui';
import { computed, ref } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import LocalTime from '@/shared/components/LocalTime.vue';
import { useI18n } from '@/shared/i18n';
import type {
    ApiApp,
    ApiIntegration,
    ApiRoleOption,
    ApiScope,
    ApiSettings,
    ApiTokenOnSite,
    ApiWrite,
} from '@/shared/types';
import AppForm from '../../../components/AppForm.vue';
import IntegrationForm from '../../../components/IntegrationForm.vue';

// Server side: modules/api/src/admin/mod.rs (apps: admin/apps.rs, integrations: admin/integrations.rs).
const props = defineProps<{
    settings: ApiSettings;
    resources: string[];
    roles: ApiRoleOption[];
    tokens: ApiTokenOnSite[];
    scopes: ApiScope[];
    apps: ApiApp[];
    integrations: ApiIntegration[];
    integrationToken: string | null;
    recentWrites: ApiWrite[];
    writesBy: string;
}>();

const registering = ref(false);
const editing = ref<number | null>(null);
const making = ref(false);
const changing = ref<number | null>(null);
const rotating = ref<number | null>(null);
const copied = ref(false);

const rotation = useForm({ expires_in_days: props.settings.maxDays });

function rotate(integration: ApiIntegration): void {
    rotation.post(`/admin/api/integrations/${integration.id}/token`, {
        preserveScroll: true,
        onSuccess: () => (rotating.value = null),
    });
}

async function copy(token: string): Promise<void> {
    await navigator.clipboard.writeText(token);
    copied.value = true;
}

// An integration's token that runs out within two weeks needs a new one soon.
function expiresSoon(integration: ApiIntegration): boolean {
    return integration.expiresAt !== null && new Date(integration.expiresAt).getTime() - Date.now() < 14 * 86_400_000;
}

const { t } = useI18n();

const form = useForm('put', '/admin/api', {
    writing: props.settings.writing,
    resources: props.settings.resources,
    write_roles: props.settings.writeRoles,
    max_days: props.settings.maxDays,
    max_tokens: props.settings.maxTokens,
    browser_origins: props.settings.browserOrigins.join('\n'),
    writes_per_minute: props.settings.writesPerMinute,
    site_writes_per_minute: props.settings.siteWritesPerMinute,
});

useUnsavedChanges(form);

const originExample = 'https://app.example.com';

function save(): void {
    form.transform((data) => ({
        ...data,
        browser_origins: data.browser_origins
            .split('\n')
            .map((entry) => entry.trim())
            .filter(Boolean),
    }));
    form.submit({
        preserveScroll: true,
        // Shows the list as it was saved: lowercase, without slashes or repeats.
        onSuccess: () => {
            form.browser_origins = props.settings.browserOrigins.join('\n');
            form.defaults();
        },
    });
}

// Each token, integration and app the list can narrow to, as the audit log records them.
const writerItems = computed(() => [
    { label: t('Every token and app'), value: 'all' },
    ...props.integrations.map((integration) => ({ label: integration.name, value: `api_token:${integration.id}` })),
    ...props.apps.map((app) => ({ label: app.name, value: `api_app:${app.id}` })),
    ...props.tokens.map((token) => ({
        label: `${token.name} · ${token.owner ?? t('Deleted account')}`,
        value: `api_token:${token.id}`,
    })),
]);
const writer = ref(props.writesBy || 'all');

function showWritesBy(source: string): void {
    router.get('/admin/api', source === 'all' ? {} : { writes_by: source }, {
        only: ['recentWrites', 'writesBy'],
        preserveScroll: true,
        preserveState: true,
        replace: true,
    });
}

const resourceItems = computed(() => props.resources.map((resource) => ({ label: resource, value: resource })));
const roleItems = computed(() => props.roles.map((role) => ({ label: role.name, value: role.key })));

function tokenScopes(token: ApiTokenOnSite): string[] {
    try {
        return JSON.parse(token.abilities) as string[];
    } catch {
        return [];
    }
}

const columns = computed<TableColumn<ApiTokenOnSite>[]>(() => [
    { accessorKey: 'name', header: t('Token') },
    { accessorKey: 'owner', header: t('Owner') },
    { accessorKey: 'abilities', header: t('Scopes') },
    { accessorKey: 'last_used_at', header: t('Last used') },
    { accessorKey: 'expires_at', header: t('Expires') },
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
]);
</script>

<template>
    <PageMeta :title="t('API')" />

    <p class="mb-6 max-w-3xl text-sm text-muted">
        {{
            t(
                'People make tokens under Settings → API tokens on the site, for scripts and apps that use the API as them. A token can read until you let the API write here, and can only ever do what its owner’s role allows.',
            )
        }}
    </p>

    <form class="mb-10 max-w-3xl space-y-5" @submit.prevent="save">
        <UFormField
            name="writing"
            :help="t('Off stops every write at once and keeps these settings and every token.')"
            :error="form.errors.writing"
        >
            <USwitch v-model="form.writing" :label="t('Let the API write on this site')" />
        </UFormField>

        <UFormField
            :label="t('What it may write')"
            name="resources"
            :help="t('A token needs the resource’s scope as well, such as pages:write.')"
            :error="form.errors.resources"
        >
            <UCheckboxGroup
                v-if="resourceItems.length"
                v-model="form.resources"
                :items="resourceItems"
                class="font-mono"
            />
            <p v-else class="text-sm text-muted">{{ t('No module offers anything to write yet.') }}</p>
        </UFormField>

        <UFormField
            :label="t('Who may make tokens that write')"
            name="write_roles"
            :help="t('Others can still make tokens that read.')"
            :error="form.errors.write_roles"
        >
            <UCheckboxGroup v-model="form.write_roles" :items="roleItems" />
        </UFormField>

        <div class="flex flex-wrap items-start gap-3">
            <UFormField
                :label="t('Longest a token that writes lasts (days)')"
                name="max_days"
                :help="t('Tokens that only read may last up to a year, or never expire.')"
                :error="form.errors.max_days"
            >
                <UInputNumber v-model="form.max_days" :min="1" :max="365" class="w-40" />
            </UFormField>
            <UFormField :label="t('Most tokens per person')" name="max_tokens" :error="form.errors.max_tokens">
                <UInputNumber v-model="form.max_tokens" :min="1" :max="100" class="w-40" />
            </UFormField>
        </div>

        <div class="flex flex-wrap items-start gap-3">
            <UFormField
                :label="t('Writes a minute per token or app')"
                name="writes_per_minute"
                :error="form.errors.writes_per_minute"
            >
                <UInputNumber v-model="form.writes_per_minute" :min="1" :max="600" class="w-40" />
            </UFormField>
            <UFormField
                :label="t('Writes a minute on this site')"
                name="site_writes_per_minute"
                :help="t('From every token and app together. Reads aren’t counted.')"
                :error="form.errors.site_writes_per_minute"
            >
                <UInputNumber v-model="form.site_writes_per_minute" :min="1" :max="6000" class="w-40" />
            </UFormField>
        </div>

        <UFormField
            :label="t('Websites that may write from a browser')"
            name="browser_origins"
            :help="
                t(
                    'One address per line, such as https://app.example.com. Leave empty so only servers and apps can write; reading works from any website.',
                )
            "
            :error="form.errors.browser_origins"
        >
            <UTextarea v-model="form.browser_origins" :rows="3" class="w-full font-mono" :placeholder="originExample" />
        </UFormField>

        <UButton type="submit" :label="t('Save')" :loading="form.processing" />
    </form>

    <div class="mb-3 flex items-center justify-between gap-3">
        <h2 class="text-base font-semibold">{{ t('Apps') }}</h2>
        <UModal v-model:open="registering" :title="t('Register an app')">
            <UButton icon="i-lucide-plus" :label="t('Register an app')" size="sm" />
            <template #body>
                <AppForm :scopes="scopes" @saved="registering = false" />
            </template>
        </UModal>
    </div>
    <p class="mb-4 max-w-3xl text-sm text-muted">
        {{
            t(
                'Apps others use, such as a mobile app, sign people in with OAuth: each person approves it on a consent screen, and it then works as them. Give its developers the client ID; apps have no secret.',
            )
        }}
    </p>
    <div class="mb-10 grid gap-4">
        <p v-if="apps.length === 0" class="text-sm text-muted">{{ t('No apps yet.') }}</p>
        <div v-for="app in apps" :key="app.id" class="rounded-lg border border-default p-4">
            <div class="flex flex-wrap items-start justify-between gap-3">
                <div class="min-w-0">
                    <p class="font-medium">{{ app.name }}</p>
                    <p class="text-xs text-muted">
                        {{ t('Client ID') }} <code class="font-mono select-all">{{ app.clientId }}</code>
                    </p>
                    <p class="text-xs text-muted">
                        <template v-if="app.registeredBy"
                            >{{ t('Registered by :name', { name: app.registeredBy }) }} ·
                        </template>
                        <LocalTime :value="app.createdAt" />
                    </p>
                </div>
                <div class="flex items-center gap-1">
                    <UModal
                        :open="editing === app.id"
                        :title="t('Change “:name”', { name: app.name })"
                        @update:open="(open: boolean) => (editing = open ? app.id : null)"
                    >
                        <UButton
                            icon="i-lucide-pencil"
                            color="neutral"
                            variant="ghost"
                            size="sm"
                            :aria-label="t('Edit')"
                        />
                        <template #body>
                            <AppForm :app="app" :scopes="scopes" @saved="editing = null" />
                        </template>
                    </UModal>
                    <ConfirmDelete
                        :url="`/admin/api/apps/${app.id}`"
                        :title="t('Remove “:name”?', { name: app.name })"
                        :description="
                            t('Everyone who connected it is disconnected at once, and it can’t sign anyone in again.')
                        "
                    />
                </div>
            </div>
            <div class="mt-3 flex flex-wrap gap-1">
                <UBadge
                    v-for="scope in app.scopes"
                    :key="scope"
                    :label="scope"
                    :color="scope.endsWith(':read') ? 'neutral' : 'warning'"
                    variant="subtle"
                    class="font-mono"
                />
            </div>
            <ul class="mt-2 font-mono text-xs text-muted">
                <li v-for="uri in app.redirectUris" :key="uri" class="break-all">{{ uri }}</li>
            </ul>

            <div class="mt-4 flex items-center justify-between gap-3">
                <h3 class="text-sm font-medium">
                    {{ t('Connected by :count', { count: app.connections.length }) }}
                </h3>
                <UModal
                    v-if="app.connections.length"
                    :title="t('Disconnect everyone from “:name”?', { name: app.name })"
                    :description="
                        t('Its tokens stop working at once. The app stays registered, and people can approve it again.')
                    "
                >
                    <UButton :label="t('Disconnect everyone')" color="error" variant="outline" size="xs" />
                    <template #footer="{ close }">
                        <div class="flex w-full justify-end gap-2">
                            <UButton :label="t('Cancel')" color="neutral" variant="outline" @click="close" />
                            <UButton
                                :label="t('Disconnect everyone')"
                                color="error"
                                @click="
                                    router.delete(`/admin/api/apps/${app.id}/connections`, {
                                        preserveScroll: true,
                                        onFinish: close,
                                    })
                                "
                            />
                        </div>
                    </template>
                </UModal>
            </div>
            <ul v-if="app.connections.length" class="mt-2 divide-y divide-default text-sm">
                <li v-for="(connection, index) in app.connections" :key="index" class="flex flex-wrap gap-x-3 py-1.5">
                    <span>{{ connection.person ?? t('Deleted account') }}</span>
                    <span class="font-mono text-xs text-muted">{{ connection.scopes.join(' ') }}</span>
                    <span class="text-xs text-muted">
                        <template v-if="connection.lastUsedAt">
                            {{ t('Last used') }} <LocalTime :value="connection.lastUsedAt" />
                        </template>
                        <template v-else>{{ t('Never used') }}</template>
                    </span>
                </li>
            </ul>
        </div>
    </div>

    <div class="mb-3 flex items-center justify-between gap-3">
        <h2 class="text-base font-semibold">{{ t('Integrations') }}</h2>
        <UModal v-model:open="making" :title="t('Make an integration')">
            <UButton icon="i-lucide-plus" :label="t('Make an integration')" size="sm" />
            <template #body>
                <IntegrationForm :roles="roles" :scopes="scopes" :max-days="settings.maxDays" @saved="making = false" />
            </template>
        </UModal>
    </div>
    <p class="mb-4 max-w-3xl text-sm text-muted">
        {{
            t(
                'For a server rather than a person, such as an import or a sync. Each has an account of its own that can’t sign in, with a role on this site, and one token that expires.',
            )
        }}
    </p>
    <UAlert
        v-if="integrationToken"
        icon="i-lucide-key-round"
        color="primary"
        variant="subtle"
        :title="t('Copy the new token now')"
        :description="t('For your security it won’t be shown again.')"
        class="mb-4 max-w-3xl"
    >
        <template #actions>
            <code class="min-w-0 flex-1 truncate rounded bg-muted px-2 py-1 font-mono text-xs select-all">{{
                integrationToken
            }}</code>
            <UButton
                icon="i-lucide-copy"
                :label="copied ? t('Copied') : t('Copy')"
                size="xs"
                variant="outline"
                @click="copy(integrationToken)"
            />
        </template>
    </UAlert>
    <div class="mb-10 grid gap-4">
        <p v-if="integrations.length === 0" class="text-sm text-muted">{{ t('No integrations yet.') }}</p>
        <div v-for="integration in integrations" :key="integration.id" class="rounded-lg border border-default p-4">
            <div class="flex flex-wrap items-start justify-between gap-3">
                <div class="min-w-0">
                    <p class="font-medium">{{ integration.name }}</p>
                    <p class="text-xs text-muted">
                        <span class="font-mono">{{ integration.prefix }}…</span> ·
                        {{ roles.find((role) => role.key === integration.role)?.name ?? integration.role }}
                    </p>
                    <p class="text-xs text-muted">
                        <template v-if="integration.lastUsedAt">
                            {{ t('Last used') }} <LocalTime :value="integration.lastUsedAt" />
                        </template>
                        <template v-else>{{ t('Never used') }}</template>
                        ·
                        <span :class="expiresSoon(integration) ? 'font-medium text-warning' : ''">
                            {{ t('Expires') }} <LocalTime v-if="integration.expiresAt" :value="integration.expiresAt" />
                        </span>
                    </p>
                </div>
                <div class="flex items-center gap-1">
                    <UModal
                        :open="rotating === integration.id"
                        :title="t('New token for “:name”', { name: integration.name })"
                        :description="
                            t('The old token stops working at once. Put the new one where the integration runs.')
                        "
                        @update:open="(open: boolean) => (rotating = open ? integration.id : null)"
                    >
                        <UButton
                            icon="i-lucide-refresh-cw"
                            :label="t('Rotate')"
                            color="neutral"
                            variant="ghost"
                            size="sm"
                        />
                        <template #body>
                            <form class="space-y-4" @submit.prevent="rotate(integration)">
                                <UFormField
                                    :label="t('Expires after (days)')"
                                    name="expires_in_days"
                                    :error="rotation.errors.expires_in_days"
                                >
                                    <UInputNumber v-model="rotation.expires_in_days" :min="1" :max="365" class="w-40" />
                                </UFormField>
                                <UButton type="submit" :label="t('Make a new token')" :loading="rotation.processing" />
                            </form>
                        </template>
                    </UModal>
                    <UModal
                        :open="changing === integration.id"
                        :title="t('Change “:name”', { name: integration.name })"
                        @update:open="(open: boolean) => (changing = open ? integration.id : null)"
                    >
                        <UButton
                            icon="i-lucide-pencil"
                            color="neutral"
                            variant="ghost"
                            size="sm"
                            :aria-label="t('Edit')"
                        />
                        <template #body>
                            <IntegrationForm
                                :integration="integration"
                                :roles="roles"
                                :scopes="scopes"
                                :max-days="settings.maxDays"
                                @saved="changing = null"
                            />
                        </template>
                    </UModal>
                    <ConfirmDelete
                        :url="`/admin/api/integrations/${integration.id}`"
                        :title="t('Remove “:name”?', { name: integration.name })"
                        :description="
                            t(
                                'Its token stops working at once. Its account is suspended and stays in the audit log; delete it under Users if you like.',
                            )
                        "
                    />
                </div>
            </div>
            <div class="mt-3 flex flex-wrap gap-1">
                <UBadge
                    v-for="scope in integration.scopes"
                    :key="scope"
                    :label="scope"
                    :color="scope.endsWith(':read') ? 'neutral' : 'warning'"
                    variant="subtle"
                    class="font-mono"
                />
            </div>
            <p class="mt-2 text-xs text-muted">
                <template v-if="integration.allowedIps.length">
                    {{ t('Works only from') }}
                    <span class="font-mono">{{ integration.allowedIps.join(', ') }}</span>
                </template>
                <template v-else>{{ t('Works from anywhere') }}</template>
            </p>
        </div>
    </div>

    <h2 class="mb-3 text-base font-semibold">{{ t('Tokens that work on this site') }}</h2>
    <UTable :data="tokens" :columns="columns" class="rounded-lg border border-default" :empty="t('No tokens yet.')">
        <template #name-cell="{ row }">
            <p class="font-medium">{{ row.original.name }}</p>
            <p class="font-mono text-xs text-muted">{{ row.original.prefix }}…</p>
        </template>
        <template #owner-cell="{ row }">
            <span v-if="row.original.owner">{{ row.original.owner }}</span>
            <span v-else class="text-muted">{{ t('Deleted account') }}</span>
        </template>
        <template #abilities-cell="{ row }">
            <div class="flex flex-wrap gap-1">
                <UBadge
                    v-for="scope in tokenScopes(row.original)"
                    :key="scope"
                    :label="scope"
                    :color="scope.endsWith(':read') || scope === '*' ? 'neutral' : 'warning'"
                    variant="subtle"
                    class="font-mono"
                />
            </div>
        </template>
        <template #last_used_at-cell="{ row }">
            <LocalTime v-if="row.original.last_used_at" :value="row.original.last_used_at" />
            <span v-else class="text-muted">{{ t('Never') }}</span>
        </template>
        <template #expires_at-cell="{ row }">
            <LocalTime v-if="row.original.expires_at" :value="row.original.expires_at" />
            <span v-else class="text-muted">{{ t('Never') }}</span>
        </template>
        <template #actions-cell="{ row }">
            <ConfirmDelete
                :url="`/admin/api/tokens/${row.original.id}`"
                :title="t('Revoke “:name”?', { name: row.original.name })"
                :description="t('Apps using it stop working at once. Its owner can make a new one.')"
            />
        </template>
    </UTable>

    <div class="mt-10 mb-3 flex flex-wrap items-center justify-between gap-3">
        <h2 class="text-base font-semibold">{{ t('Recent writes') }}</h2>
        <USelect
            v-model="writer"
            :items="writerItems"
            :aria-label="t('Whose writes')"
            class="w-72"
            @update:model-value="(source: string) => showWritesBy(source)"
        />
    </div>
    <p class="mb-4 max-w-3xl text-sm text-muted">
        {{ t('The latest changes made through the API, from the audit log.') }}
    </p>
    <p v-if="recentWrites.length === 0" class="text-sm text-muted">{{ t('Nothing written through the API yet.') }}</p>
    <ul v-else class="divide-y divide-default rounded-lg border border-default text-sm">
        <li v-for="entry in recentWrites" :key="entry.id" class="flex flex-wrap items-baseline gap-x-3 px-4 py-2">
            <span class="min-w-0 flex-1">{{ entry.description }}</span>
            <span class="text-xs text-muted">{{ entry.via }}</span>
            <span v-if="entry.actor" class="text-xs text-muted">{{ entry.actor }}</span>
            <LocalTime :value="entry.createdAt" class="text-xs text-muted" />
        </li>
    </ul>
</template>
