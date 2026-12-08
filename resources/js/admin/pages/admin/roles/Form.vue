<script setup lang="ts">
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useForm } from '@inertiajs/vue3';
import { computed } from 'vue';
import type { PermissionOption, Role } from '@/shared/types';
import { useI18n } from '@/shared/i18n';

const props = defineProps<{
    role: Role | null;
    rolePermissions: string[];
    permissions: PermissionOption[];
}>();

const { t } = useI18n();

const isAdminRole = props.role?.key === 'admin';

// The core's permissions first, then each module's under its name.
const groups = computed(() => {
    const byModule = new Map<string | null, PermissionOption[]>();
    for (const permission of props.permissions) {
        byModule.set(permission.module, [...(byModule.get(permission.module) ?? []), permission]);
    }
    return [...byModule].map(([module, permissions]) => ({ module, permissions }));
});

// Precognition: the role's rules are checked live by the same Rust validation as the save.
const form = useForm(props.role ? 'put' : 'post', props.role ? `/admin/roles/${props.role.id}` : '/admin/roles', {
    name: props.role?.name ?? '',
    key: props.role?.key ?? '',
    description: props.role?.description ?? '',
    permissions: [...props.rolePermissions],
});

function toggle(key: string, on: boolean | 'indeterminate'): void {
    form.permissions = on === true ? [...form.permissions, key] : form.permissions.filter((p) => p !== key);
}

useUnsavedChanges(form);
</script>

<template>
    <PageMeta :title="role ? t('Edit role: :name', { name: role.name }) : t('New role')" />
    <form class="max-w-2xl space-y-5" @submit.prevent="form.submit({ preserveScroll: true })">
        <UFormField :label="t('Name')" name="name" required :error="form.errors.name">
            <UInput v-model="form.name" class="w-full" maxlength="64" @blur="form.validate('name')" />
        </UFormField>

        <UFormField
            :label="t('Key')"
            name="key"
            required
            :help="t('Lowercase letters, numbers and underscores. Built-in roles keep theirs.')"
            :error="form.errors.key"
        >
            <UInput
                v-model="form.key"
                class="w-full font-mono"
                maxlength="32"
                :disabled="role?.is_system"
                @blur="form.validate('key')"
            />
        </UFormField>

        <UFormField :label="t('Description')" name="description" :error="form.errors.description">
            <UInput v-model="form.description" class="w-full" maxlength="255" />
        </UFormField>

        <UFormField :label="t('Permissions')" :error="form.errors.permissions">
            <UAlert
                v-if="isAdminRole"
                color="info"
                variant="subtle"
                :title="t('The admin role always has every permission.')"
                class="mb-3"
            />
            <div v-for="group in groups" :key="group.module ?? ''" class="mb-4">
                <USeparator v-if="group.module" :label="group.module" class="mb-3" />
                <div class="grid gap-2 sm:grid-cols-2">
                    <UCheckbox
                        v-for="permission in group.permissions"
                        :key="permission.key"
                        :model-value="isAdminRole || form.permissions.includes(permission.key)"
                        :disabled="isAdminRole"
                        :label="permission.label"
                        :description="permission.key"
                        @update:model-value="(on: boolean | 'indeterminate') => toggle(permission.key, on)"
                    />
                </div>
            </div>
        </UFormField>

        <div class="flex gap-2">
            <UButton
                type="submit"
                :label="role ? t('Save') : t('Create role')"
                :loading="form.processing"
                :disabled="isAdminRole"
            />
            <UButton :label="t('Back')" color="neutral" variant="outline" to="/admin/roles" />
        </div>
    </form>
</template>
