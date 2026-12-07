<script setup lang="ts">
import PageMeta from '@/admin/components/PageMeta.vue';
import { useForm } from '@inertiajs/vue3';
import { useI18n } from '@/shared/i18n';

const form = useForm({ password: '' });

const { t } = useI18n();
</script>

<template>
    <PageMeta
        :title="t('Confirm your password')"
        :description="
            t(
                'This is a sensitive action. Confirm your password to continue; you won\'t be asked again for three hours.',
            )
        "
    />
    <form class="space-y-4" @submit.prevent="form.post('/confirm-password', { onFinish: () => form.reset() })">
        <UFormField :label="t('Password')" name="password" :error="form.errors.password">
            <UInput
                v-model="form.password"
                type="password"
                autocomplete="current-password"
                class="w-full"
                required
                autofocus
            />
        </UFormField>
        <UButton type="submit" :label="t('Confirm')" block :loading="form.processing" />
    </form>
</template>
