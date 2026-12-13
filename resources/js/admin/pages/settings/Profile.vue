<script setup lang="ts">
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useForm } from '@inertiajs/vue3';
import type { User } from '@/shared/types';
import { useI18n } from '@/shared/i18n';

const props = defineProps<{ user: User }>();

const form = useForm({ name: props.user.name, email: props.user.email, current_password: '' });

function submit(): void {
    form.put('/settings/profile', { preserveScroll: true, onFinish: () => form.reset('current_password') });
}

const { t } = useI18n();

useUnsavedChanges(form);
</script>

<template>
    <PageMeta :title="t('Profile')" :description="t('Your name and the email address you sign in with.')" />
    <form class="space-y-5" @submit.prevent="submit">
        <UFormField :label="t('Name')" name="name" required :error="form.errors.name">
            <UInput v-model="form.name" autocomplete="name" maxlength="255" class="w-full" />
        </UFormField>
        <UFormField :label="t('Email')" name="email" required :error="form.errors.email">
            <UInput v-model="form.email" type="email" autocomplete="username" maxlength="255" class="w-full" />
            <template v-if="!user.email_verified_at" #help>
                {{ t("This address isn't confirmed yet.") }}
                <ULink to="/verify-email" class="text-primary hover:underline">{{ t('Confirm it') }}</ULink>
            </template>
        </UFormField>
        <UFormField
            :label="t('Current password')"
            name="current_password"
            required
            :help="t('Required to confirm changes to your account.')"
            :error="form.errors.current_password"
        >
            <UInput v-model="form.current_password" type="password" autocomplete="current-password" class="w-full" />
        </UFormField>
        <UButton type="submit" :label="t('Save changes')" :loading="form.processing" />
    </form>
</template>
