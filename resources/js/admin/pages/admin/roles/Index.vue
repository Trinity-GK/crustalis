<script setup lang="ts">
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import type { TableColumn } from '@nuxt/ui';
import { computed } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import type { RoleRow } from '@/shared/types';
import { useI18n } from '@/shared/i18n';

const props = defineProps<{ roles: RoleRow[]; permissions: { key: string; label: string }[] }>();

const { t } = useI18n();
const labels = computed(() => new Map(props.permissions.map((permission) => [permission.key, permission.label])));

const columns = computed<TableColumn<RoleRow>[]>(() => [
    { accessorKey: 'name', header: t('Role') },
    { accessorKey: 'permissionKeys', header: t('Permissions') },
    { accessorKey: 'usersCount', header: t('Users') },
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
]);
</script>

<template>
    <PageMeta :title="t('Roles')" />
    <PageActions>
        <UButton :label="t('New role')" icon="i-lucide-plus" to="/admin/roles/create" />
    </PageActions>

    <UTable :data="roles" :columns="columns" class="rounded-lg border border-default">
        <template #name-cell="{ row }">
            <div>
                <p class="font-medium text-highlighted">
                    {{ row.original.name }}
                    <UBadge
                        v-if="row.original.is_system"
                        :label="t('Built-in')"
                        size="sm"
                        variant="subtle"
                        color="neutral"
                    />
                </p>
                <p class="text-xs text-muted">{{ row.original.description }}</p>
            </div>
        </template>
        <template #permissionKeys-cell="{ row }">
            <span v-if="row.original.key === 'admin'" class="text-sm text-muted">{{ t('Every permission') }}</span>
            <div v-else class="flex max-w-md flex-wrap gap-1">
                <UBadge
                    v-for="key in row.original.permissionKeys.slice(0, 6)"
                    :key="key"
                    :label="labels.get(key) ?? key"
                    :title="key"
                    size="sm"
                    variant="outline"
                />
                <UBadge
                    v-if="row.original.permissionKeys.length > 6"
                    :label="t('+:count more', { count: String(row.original.permissionKeys.length - 6) })"
                    :title="
                        row.original.permissionKeys
                            .slice(6)
                            .map((key) => labels.get(key) ?? key)
                            .join('\n')
                    "
                    size="sm"
                    color="neutral"
                    variant="subtle"
                />
                <span v-if="!row.original.permissionKeys.length" class="text-xs text-muted">{{ t('None') }}</span>
            </div>
        </template>
        <template #usersCount-cell="{ row }">
            <ULink
                v-if="row.original.usersCount"
                :to="`/admin/users?role=${encodeURIComponent(row.original.key)}`"
                class="text-primary hover:underline"
            >
                {{ row.original.usersCount }}
            </ULink>
            <span v-else class="text-muted">0</span>
        </template>
        <template #actions-cell="{ row }">
            <div class="flex justify-end gap-1">
                <UButton
                    v-if="row.original.canEdit"
                    icon="i-lucide-pencil"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    :aria-label="t('Edit')"
                    :to="`/admin/roles/${row.original.id}/edit`"
                />
                <UTooltip
                    v-if="!row.original.is_system && row.original.usersCount > 0"
                    :text="t('Give its :count users another role first.', { count: String(row.original.usersCount) })"
                >
                    <UButton
                        icon="i-lucide-trash-2"
                        color="neutral"
                        variant="ghost"
                        size="sm"
                        disabled
                        :aria-label="
                            t('Give its :count users another role first.', { count: String(row.original.usersCount) })
                        "
                    />
                </UTooltip>
                <ConfirmDelete
                    v-if="!row.original.is_system && row.original.usersCount === 0"
                    :url="`/admin/roles/${row.original.id}`"
                    :title="t('Delete the :name role?', { name: row.original.name })"
                    :description="t('This can\'t be undone.')"
                />
            </div>
        </template>
    </UTable>
</template>
