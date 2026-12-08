<script setup lang="ts">
import PageMeta from '@/admin/components/PageMeta.vue';
import { useForm } from '@inertiajs/vue3';
import { useI18n } from '@/shared/i18n';
import type { Honeypot } from '@/shared/types';

const props = defineProps<{ honeypot: Honeypot }>();

const form = useForm({ email: '', website: '', form_token: props.honeypot.token });

const { t } = useI18n();
</script>

<template>
    <PageMeta :title="t('Sign in by email')" :description="t('We\'ll email you a link that signs you in once.')" />
    <form class="space-y-4" @submit.prevent="form.post('/login/link')">
        <UFormField :label="t('Email')" name="email" :error="form.errors.email">
            <UInput v-model="form.email" type="email" autocomplete="username" class="w-full" required autofocus />
        </UFormField>

        <UButton type="submit" :label="t('Email me a link')" block :loading="form.processing" />
        <UButton :label="t('Back to sign in')" color="neutral" variant="ghost" block to="/login" />
    </form>
</template>
