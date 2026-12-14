<script setup lang="ts">
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { router, usePage } from '@inertiajs/vue3';
import type { TableColumn } from '@nuxt/ui';
import { computed, ref } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import type { Paginated, RoleOption, User } from '@/shared/types';
import { useI18n } from '@/shared/i18n';

const props = defineProps<{
    users: Paginated<User>;
    roles: RoleOption[];
    filters: { search: string; role: string | null };
}>();

const { t } = useI18n();

const search = ref(props.filters.search);
const role = ref(props.filters.role ?? 'all');
const roleItems = computed(() => [{ label: t('All roles'), value: 'all' }, ...props.roles]);

function filter(): void {
    router.get(
        '/admin/users',
        { search: search.value || undefined, role: role.value === 'all' ? undefined : role.value },
        { preserveState: true, preserveScroll: true, replace: true },
    );
}

function pageUrl(page: number): string {
    const query = new URLSearchParams({ page: String(page) });
    if (search.value) query.set('search', search.value);
    if (role.value !== 'all') query.set('role', role.value);
    return `/admin/users?${query}`;
}

function roleName(key: string): string {
    return props.roles.find((option) => option.value === key)?.label ?? key;
}

const page = usePage();

const columns = computed<TableColumn<User>[]>(() => [
    { accessorKey: 'name', header: t('Name') },
    { accessorKey: 'email', header: t('Email') },
    { accessorKey: 'role', header: t('Role') },
    { accessorKey: 'suspended_at', header: t('Status') },
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
]);

const roleColors: Record<string, 'neutral' | 'info' | 'primary'> = {
    user: 'neutral',
    editor: 'info',
    admin: 'primary',
};
</script>

<template>
    <PageMeta :title="t('Users')" />
    <PageActions>
        <UButton :label="t('New user')" icon="i-lucide-user-plus" to="/admin/users/create" />
    </PageActions>

    <form class="mb-4 flex flex-wrap items-center gap-2" @submit.prevent="filter">
        <UInput v-model="search" icon="i-lucide-search" :placeholder="t('Search name or email')" class="w-64" />
        <USelect v-model="role" :items="roleItems" class="w-44" @update:model-value="filter" />
        <UButton type="submit" :label="t('Search')" color="neutral" variant="outline" />
    </form>

    <UTable
        :data="users.data"
        :columns="columns"
        :empty="t('No users found.')"
        class="rounded-lg border border-default"
    >
        <template #name-cell="{ row }">
            <div class="flex items-center gap-2">
                <UAvatar :alt="row.original.name" size="xs" />
                <ULink
                    :to="`/admin/users/${row.original.id}/edit`"
                    class="font-medium text-highlighted hover:underline"
                >
                    {{ row.original.name }}
                </ULink>
            </div>
        </template>
        <template #role-cell="{ row }">
            <UBadge
                :color="roleColors[row.original.role] ?? 'neutral'"
                variant="subtle"
                :label="roleName(row.original.role)"
            />
        </template>
        <template #suspended_at-cell="{ row }">
            <UBadge v-if="row.original.suspended_at" color="error" variant="subtle" :label="t('Suspended')" />
            <UBadge v-else color="success" variant="subtle" :label="t('Active')" />
            <UBadge
                v-if="row.original.service_account"
                color="neutral"
                variant="outline"
                icon="i-lucide-server"
                :label="t('Service account')"
                class="ms-1"
            />
            <UBadge
                v-if="row.original.two_factor_confirmed_at"
                color="neutral"
                variant="outline"
                icon="i-lucide-shield-check"
                :label="t('2FA')"
                class="ms-1"
            />
        </template>
        <template #actions-cell="{ row }">
            <div class="flex justify-end gap-1">
                <UButton
                    icon="i-lucide-pencil"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    :aria-label="t('Edit')"
                    :to="`/admin/users/${row.original.id}/edit`"
                />
                <ConfirmDelete
                    v-if="row.original.id !== page.props.auth.user?.id"
                    :url="`/admin/users/${row.original.id}`"
                    :title="t('Delete :name?', { name: row.original.name })"
                    :description="t(':email will lose access permanently.', { email: row.original.email })"
                />
            </div>
        </template>
    </UTable>

    <div v-if="users.last_page > 1" class="mt-4 flex justify-center">
        <UPagination :page="users.current_page" :total="users.total" :items-per-page="25" :to="pageUrl" />
    </div>
</template>
