<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { computed } from 'vue';
import { useI18n } from '@/shared/i18n';
import type { RoleOption, SiteRoleChoice } from '@/shared/types';

// Someone's role on each site where it differs from their role everywhere
// (src/http/handlers/admin/user_site_roles.rs). Only shown to admins, with more than one site.
const props = defineProps<{ userId: number; sites: SiteRoleChoice[]; roles: RoleOption[] }>();

const { t } = useI18n();

const SAME = '';
const form = useForm('put', `/admin/users/${props.userId}/site-roles`, {
    roles: Object.fromEntries(props.sites.map((site) => [String(site.site_id), site.role ?? SAME])),
});

const items = computed(() => [
    { label: t('Same as their role'), value: SAME },
    ...props.roles.filter((role) => role.value !== 'admin'),
]);

function save(): void {
    form.transform((data) => ({
        roles: Object.fromEntries(Object.entries(data.roles).map(([site, role]) => [site, role || null])),
    })).submit({ preserveScroll: true });
}
</script>

<template>
    <UCard>
        <template #header>
            <p class="text-sm font-medium">{{ t('Roles on each site') }}</p>
            <p class="text-sm text-muted">
                {{ t('Their role above applies on every site unless one is chosen here.') }}
            </p>
        </template>

        <form class="space-y-4" @submit.prevent="save">
            <UFormField v-for="site in sites" :key="site.site_id" :label="site.site_name">
                <USelect v-model="form.roles[String(site.site_id)]" :items="items" class="w-full sm:w-80" />
            </UFormField>
            <p v-if="form.errors.roles" class="text-sm text-error">{{ form.errors.roles }}</p>
            <UButton type="submit" :label="t('Save roles')" :loading="form.processing" color="neutral" />
        </form>
    </UCard>
</template>
