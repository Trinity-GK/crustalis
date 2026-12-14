<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import type { TableColumn } from '@nuxt/ui';
import { computed } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import LocalTime from '@/shared/components/LocalTime.vue';
import { useI18n } from '@/shared/i18n';
import type { ApiRoleOption, ApiSettings, ApiTokenOnSite } from '@/shared/types';

// Server side: modules/api/src/admin/mod.rs.
const props = defineProps<{
    settings: ApiSettings;
    resources: string[];
    roles: ApiRoleOption[];
    tokens: ApiTokenOnSite[];
}>();

const { t } = useI18n();

const form = useForm('put', '/admin/api', {
    writing: props.settings.writing,
    resources: props.settings.resources,
    write_roles: props.settings.writeRoles,
    max_days: props.settings.maxDays,
    max_tokens: props.settings.maxTokens,
});

useUnsavedChanges(form);

function save(): void {
    form.submit({ preserveScroll: true });
}

const resourceItems = computed(() => props.resources.map((resource) => ({ label: resource, value: resource })));
const roleItems = computed(() => props.roles.map((role) => ({ label: role.name, value: role.key })));

function scopes(token: ApiTokenOnSite): string[] {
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

        <UButton type="submit" :label="t('Save')" :loading="form.processing" />
    </form>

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
                    v-for="scope in scopes(row.original)"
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
</template>
