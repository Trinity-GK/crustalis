<script setup lang="ts">
import { usePage } from '@inertiajs/vue3';
import type { TableColumn } from '@nuxt/ui';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import AdminLayout from '@/admin/layouts/AdminLayout.vue';
import type { Paginated, Role, User } from '@/shared/types';

defineProps<{ users: Paginated<User> }>();

const page = usePage();

const columns: TableColumn<User>[] = [
    { accessorKey: 'name', header: 'Name' },
    { accessorKey: 'email', header: 'Email' },
    { accessorKey: 'role', header: 'Role' },
    { accessorKey: 'suspended_at', header: 'Status' },
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
];

const roleColors: Record<Role, 'neutral' | 'info' | 'primary'> = {
    user: 'neutral',
    editor: 'info',
    admin: 'primary',
};
</script>

<template>
    <AdminLayout title="Users">
        <template #actions>
            <UButton label="New user" icon="i-lucide-user-plus" to="/admin/users/create" />
        </template>

        <UTable :data="users.data" :columns="columns" class="rounded-lg border border-default">
            <template #name-cell="{ row }">
                <div class="flex items-center gap-2">
                    <UAvatar :alt="row.original.name" size="xs" />
                    <span class="font-medium text-highlighted">{{ row.original.name }}</span>
                </div>
            </template>
            <template #role-cell="{ row }">
                <UBadge
                    :color="roleColors[row.original.role]"
                    variant="subtle"
                    class="capitalize"
                    :label="row.original.role"
                />
            </template>
            <template #suspended_at-cell="{ row }">
                <UBadge v-if="row.original.suspended_at" color="error" variant="subtle" label="Suspended" />
                <UBadge v-else color="success" variant="subtle" label="Active" />
            </template>
            <template #actions-cell="{ row }">
                <div class="flex justify-end gap-1">
                    <UButton
                        icon="i-lucide-pencil"
                        color="neutral"
                        variant="ghost"
                        size="sm"
                        aria-label="Edit"
                        :to="`/admin/users/${row.original.id}/edit`"
                    />
                    <ConfirmDelete
                        v-if="row.original.id !== page.props.auth.user?.id"
                        :url="`/admin/users/${row.original.id}`"
                        :title="`Delete ${row.original.name}?`"
                        :description="`${row.original.email} will lose access permanently.`"
                    />
                </div>
            </template>
        </UTable>

        <div v-if="users.last_page > 1" class="mt-4 flex justify-center">
            <UPagination
                :page="users.current_page"
                :total="users.total"
                :items-per-page="25"
                :to="(page: number) => `/admin/users?page=${page}`"
            />
        </div>
    </AdminLayout>
</template>
