<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import { ref } from 'vue';
import AdminLayout from '@/admin/layouts/AdminLayout.vue';
import type { Role, User } from '@/shared/types';

const props = defineProps<{ user: User | null; isSelf?: boolean }>();

// Precognition: the same Rust rules that guard the save run live as fields lose focus.
const form = useForm(props.user ? 'put' : 'post', props.user ? `/admin/users/${props.user.id}` : '/admin/users', {
    name: props.user?.name ?? '',
    email: props.user?.email ?? '',
    role: (props.user?.role ?? 'user') as Role,
    suspended: props.user?.suspended_at != null,
    password: '',
    password_confirmation: '',
});

const roles = [
    { label: 'User', value: 'user' },
    { label: 'Editor (manages pages)', value: 'editor' },
    { label: 'Admin (manages pages and users)', value: 'admin' },
];

function submit(): void {
    form.submit({ preserveScroll: true, onFinish: () => form.reset('password', 'password_confirmation') });
}

const resetOpen = ref(false);

function resetTwoFactor(): void {
    router.delete(`/admin/users/${props.user?.id}/two-factor`, {
        preserveScroll: true,
        onFinish: () => (resetOpen.value = false),
    });
}
</script>

<template>
    <AdminLayout :title="user ? `Edit: ${user.name}` : 'New user'">
        <form class="max-w-xl space-y-5" @submit.prevent="submit">
            <UFormField label="Name" name="name" required :error="form.errors.name">
                <UInput
                    v-model="form.name"
                    class="w-full"
                    maxlength="255"
                    autocomplete="off"
                    @blur="form.validate('name')"
                />
            </UFormField>

            <UFormField label="Email" name="email" required :error="form.errors.email">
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
                label="Role"
                name="role"
                :help="isSelf ? 'You can’t change your own role.' : undefined"
                :error="form.errors.role"
            >
                <USelect v-model="form.role" :items="roles" class="w-full sm:w-80" :disabled="isSelf" />
            </UFormField>

            <UFormField v-if="user" name="suspended" :error="form.errors.suspended">
                <USwitch
                    v-model="form.suspended"
                    label="Suspended"
                    description="Suspended users can’t log in and are signed out right away."
                    :disabled="isSelf"
                />
            </UFormField>

            <UFormField v-if="user" label="Two-factor authentication">
                <div class="flex items-center gap-3">
                    <UBadge
                        :color="user.two_factor_confirmed_at ? 'success' : 'neutral'"
                        variant="subtle"
                        :label="user.two_factor_confirmed_at ? 'On' : 'Off'"
                    />
                    <UModal
                        v-if="user.two_factor_confirmed_at && !isSelf"
                        v-model:open="resetOpen"
                        title="Reset two-factor authentication?"
                        :description="`${user.name} will be able to log in with just their password until they set it up again.`"
                    >
                        <UButton label="Reset 2FA" color="warning" variant="outline" size="sm" />
                        <template #footer>
                            <div class="flex w-full justify-end gap-2">
                                <UButton label="Cancel" color="neutral" variant="outline" @click="resetOpen = false" />
                                <UButton label="Reset 2FA" color="warning" @click="resetTwoFactor" />
                            </div>
                        </template>
                    </UModal>
                </div>
            </UFormField>

            <UCard>
                <template #header>
                    <p class="text-sm font-medium">{{ user ? 'Set a new password (optional)' : 'Password' }}</p>
                </template>

                <div class="space-y-4">
                    <UFormField
                        label="Password"
                        name="password"
                        :required="!user"
                        help="At least 12 characters, with upper and lower case letters and a number."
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
                    <UFormField label="Confirm password" name="password_confirmation" :required="!user">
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
                <UButton type="submit" :label="user ? 'Save' : 'Create user'" :loading="form.processing" />
                <UButton label="Back" color="neutral" variant="outline" to="/admin/users" />
            </div>
        </form>
    </AdminLayout>
</template>
