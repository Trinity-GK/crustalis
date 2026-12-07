<script setup lang="ts">
import type { TableColumn } from '@nuxt/ui';
import { computed } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import AdminLayout from '@/admin/layouts/AdminLayout.vue';
import type { Role } from '@/shared/types';
import { useI18n } from '@/shared/i18n';

type RoleRow = Role & { permissionKeys: string[]; usersCount: number; canEdit: boolean };

defineProps<{ roles: RoleRow[] }>();

const { t } = useI18n();

const columns = computed<TableColumn<RoleRow>[]>(() => [
    { accessorKey: 'name', header: t('Role') },
    { accessorKey: 'permissionKeys', header: t('Permissions') },
    { accessorKey: 'usersCount', header: t('Users') },
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
]);
</script>

<template>
    <AdminLayout :title="t('Roles')">
        <template #actions>
            <UButton :label="t('New role')" icon="i-lucide-plus" to="/admin/roles/create" />
        </template>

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
                <div class="flex max-w-md flex-wrap gap-1">
                    <UBadge
                        v-for="key in row.original.permissionKeys"
                        :key="key"
                        :label="key"
                        size="sm"
                        variant="outline"
                    />
                    <span v-if="!row.original.permissionKeys.length" class="text-xs text-muted">{{ t('None') }}</span>
                </div>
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
                    <ConfirmDelete
                        v-if="!row.original.is_system && row.original.usersCount === 0"
                        :url="`/admin/roles/${row.original.id}`"
                        :title="t('Delete the :name role?', { name: row.original.name })"
                        :description="t('This can\'t be undone.')"
                    />
                </div>
            </template>
        </UTable>
    </AdminLayout>
</template>
