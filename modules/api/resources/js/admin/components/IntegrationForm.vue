<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { computed } from 'vue';
import { useI18n } from '@/shared/i18n';
import type { ApiIntegration, ApiRoleOption, ApiScope } from '@/shared/types';

// Makes an integration, or changes one (`integration`). Server side: modules/api/src/admin/integrations.rs.
const props = defineProps<{
    integration?: ApiIntegration;
    roles: ApiRoleOption[];
    scopes: ApiScope[];
    maxDays: number;
}>();
const emit = defineEmits<{ saved: [] }>();

const { t } = useI18n();
const example = '203.0.113.7\n10.0.0.0/8';

const form = useForm({
    name: props.integration?.name ?? '',
    role: props.integration?.role ?? '',
    scopes: props.integration?.scopes ?? ['pages:read'],
    allowed_ips: (props.integration?.allowedIps ?? []).join('\n'),
    expires_in_days: props.maxDays,
});

// Administrators can't be given to an integration (admin/integrations.rs).
const roleItems = computed(() =>
    props.roles.filter((role) => role.key !== 'admin').map((role) => ({ label: role.name, value: role.key })),
);
const scopeItems = computed(() =>
    props.scopes.map((scope) => ({ label: `${scope.key} · ${t(scope.title)}`, value: scope.key })),
);

function save(): void {
    form.transform((data) => ({
        ...data,
        allowed_ips: data.allowed_ips
            .split('\n')
            .map((entry) => entry.trim())
            .filter(Boolean),
    }));
    const options = {
        preserveScroll: true,
        onSuccess: () => {
            if (!props.integration) {
                form.reset();
            }
            emit('saved');
        },
    };
    if (props.integration) {
        form.put(`/admin/api/integrations/${props.integration.id}`, options);
    } else {
        form.post('/admin/api/integrations', options);
    }
}
</script>

<template>
    <form class="space-y-4" @submit.prevent="save">
        <UFormField
            :label="t('Name')"
            name="name"
            :help="t('The audit log shows its changes under this name.')"
            :error="form.errors.name"
        >
            <UInput v-model="form.name" maxlength="100" required class="w-full" />
        </UFormField>

        <UFormField
            :label="t('Role')"
            name="role"
            :help="t('It may do what this role may do on this site, and no more.')"
            :error="form.errors.role"
        >
            <USelect v-model="form.role" :items="roleItems" class="w-full" />
        </UFormField>

        <UFormField
            :label="t('Scopes')"
            name="scopes"
            :help="t('Only scopes its role could put on a token of its own, and writing only where the API may write.')"
            :error="form.errors.scopes"
        >
            <UCheckboxGroup v-model="form.scopes" :items="scopeItems" />
        </UFormField>

        <UFormField
            :label="t('Addresses it works from')"
            name="allowed_ips"
            :help="t('One address or range per line. Leave empty for anywhere.')"
            :error="form.errors.allowed_ips"
        >
            <UTextarea v-model="form.allowed_ips" :rows="3" class="w-full font-mono" :placeholder="example" />
        </UFormField>

        <UFormField
            v-if="!integration"
            :label="t('Expires after (days)')"
            name="expires_in_days"
            :help="t('Make a new token before then under Rotate.')"
            :error="form.errors.expires_in_days"
        >
            <UInputNumber v-model="form.expires_in_days" :min="1" :max="365" class="w-40" />
        </UFormField>

        <UButton type="submit" :label="integration ? t('Save') : t('Make integration')" :loading="form.processing" />
    </form>
</template>
