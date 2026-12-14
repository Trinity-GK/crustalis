<script setup lang="ts">
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { router, useForm } from '@inertiajs/vue3';
import { ref } from 'vue';
import UserSiteRoles from '../../../components/UserSiteRoles.vue';
import type { RoleOption, SiteRoleChoice, User } from '@/shared/types';
import { useI18n } from '@/shared/i18n';

const props = defineProps<{
    user: User | null;
    roles: RoleOption[];
    isSelf?: boolean;
    canImpersonate?: boolean;
    siteRoles?: SiteRoleChoice[];
}>();

const { t } = useI18n();

// Precognition: the same Rust rules that guard the save run live as fields lose focus.
const form = useForm(props.user ? 'put' : 'post', props.user ? `/admin/users/${props.user.id}` : '/admin/users', {
    name: props.user?.name ?? '',
    email: props.user?.email ?? '',
    role: props.user?.role ?? 'user',
    suspended: props.user?.suspended_at != null,
    password: '',
    password_confirmation: '',
});

// Only roles you may grant are offered; the server enforces the same rule.
const roleItems =
    props.user && !props.roles.some((r) => r.value === props.user?.role)
        ? [...props.roles, { label: props.user.role, value: props.user.role }]
        : props.roles;

function submit(): void {
    form.submit({
        preserveScroll: true,
        // A new user opens in their editor, the same component: it starts from the saved user.
        ...(props.user ? {} : { preserveState: 'errors' as const }),
        onFinish: () => form.reset('password', 'password_confirmation'),
    });
}

const resetOpen = ref(false);

// The server answers with a full-page redirect to the public site, signed in as this user.
function impersonate(): void {
    router.post(`/admin/users/${props.user?.id}/impersonate`);
}

function resetTwoFactor(): void {
    router.delete(`/admin/users/${props.user?.id}/two-factor`, {
        preserveScroll: true,
        onFinish: () => (resetOpen.value = false),
    });
}

useUnsavedChanges(form);
</script>

<template>
    <PageMeta :title="user ? t('Edit: :name', { name: user.name }) : t('New user')" />
    <PageActions>
        <UButton
            v-if="user && canImpersonate"
            :label="t('Sign in as this user')"
            icon="i-lucide-venetian-mask"
            color="neutral"
            variant="outline"
            @click="impersonate"
        />
    </PageActions>

    <form class="max-w-xl space-y-5" @submit.prevent="submit">
        <UFormField :label="t('Name')" name="name" required :error="form.errors.name">
            <UInput
                v-model="form.name"
                class="w-full"
                maxlength="255"
                autocomplete="off"
                @blur="form.validate('name')"
            />
        </UFormField>

        <UFormField :label="t('Email')" name="email" required :error="form.errors.email">
            <UInput
                v-model="form.email"
                type="email"
                class="w-full"
                maxlength="255"
                autocomplete="off"
                @blur="form.validate('email')"
            />
        </UFormField>

        <UFormField
            :label="t('Role')"
            name="role"
            :help="isSelf ? t('You can’t change your own role.') : undefined"
            :error="form.errors.role"
        >
            <USelect v-model="form.role" :items="roleItems" class="w-full sm:w-80" :disabled="isSelf" />
        </UFormField>

        <UFormField v-if="user" name="suspended" :error="form.errors.suspended">
            <USwitch
                v-model="form.suspended"
                :label="t('Suspended')"
                :description="t('Suspended users can’t log in and are signed out right away.')"
                :disabled="isSelf"
            />
        </UFormField>

        <UFormField v-if="user" :label="t('Two-factor authentication')">
            <div class="flex items-center gap-3">
                <UBadge
                    :color="user.two_factor_confirmed_at ? 'success' : 'neutral'"
                    variant="subtle"
                    :label="user.two_factor_confirmed_at ? t('On') : t('Off')"
                />
                <UModal
                    v-if="user.two_factor_confirmed_at && !isSelf"
                    v-model:open="resetOpen"
                    :title="t('Reset two-factor authentication?')"
                    :description="
                        t(':name will be able to log in with just their password until they set it up again.', {
                            name: user.name,
                        })
                    "
                >
                    <UButton :label="t('Reset 2FA')" color="warning" variant="outline" size="sm" />
                    <template #footer>
                        <div class="flex w-full justify-end gap-2">
                            <UButton
                                :label="t('Cancel')"
                                color="neutral"
                                variant="outline"
                                @click="resetOpen = false"
                            />
                            <UButton :label="t('Reset 2FA')" color="warning" @click="resetTwoFactor" />
                        </div>
                    </template>
                </UModal>
            </div>
        </UFormField>

        <UCard>
            <template #header>
                <p class="text-sm font-medium">{{ user ? t('Set a new password (optional)') : t('Password') }}</p>
            </template>

            <div class="space-y-4">
                <UFormField
                    :label="t('Password')"
                    name="password"
                    :required="!user"
                    :help="t('At least 12 characters, with upper and lower case letters and a number.')"
                    :error="form.errors.password"
                >
                    <UInput
                        v-model="form.password"
                        type="password"
                        class="w-full"
                        autocomplete="new-password"
                        @blur="form.validate('password')"
                    />
                </UFormField>
                <UFormField :label="t('Confirm password')" name="password_confirmation" :required="!user">
                    <UInput
                        v-model="form.password_confirmation"
                        type="password"
                        class="w-full"
                        autocomplete="new-password"
                    />
                </UFormField>
            </div>
        </UCard>

        <div class="flex gap-2">
            <UButton type="submit" :label="user ? t('Save') : t('Create user')" :loading="form.processing" />
            <UButton :label="t('Back')" color="neutral" variant="outline" to="/admin/users" />
            <UButton
                v-if="user && $page.props.auth.can.viewAudit"
                :label="t('Their activity')"
                icon="i-lucide-history"
                color="neutral"
                variant="ghost"
                :to="`/admin/audit?actor=${user.id}`"
            />
        </div>
    </form>

    <div v-if="user && siteRoles?.length" class="mt-8 max-w-xl">
        <UserSiteRoles :user-id="user.id" :sites="siteRoles" :roles="roles" />
    </div>
</template>
