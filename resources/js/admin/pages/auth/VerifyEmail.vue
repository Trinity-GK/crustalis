<script setup lang="ts">
import PageMeta from '@/admin/components/PageMeta.vue';
import { router, useForm, usePage } from '@inertiajs/vue3';
import { useI18n } from '@/shared/i18n';

defineProps<{ email: string }>();

const page = usePage();
const { t } = useI18n();
const form = useForm({});
</script>

<template>
    <PageMeta
        :title="t('Confirm your email address')"
        :description="t('We sent a link to :email. Open it to finish setting up your account.', { email })"
    />
    <div class="space-y-3">
        <UButton :label="t('Send a new link')" block :loading="form.processing" @click="form.post('/verify-email')" />
        <UButton
            v-if="page.props.accountPages"
            :label="t('Wrong address? Change it')"
            to="/settings/profile"
            color="neutral"
            variant="ghost"
            block
        />
        <UButton :label="t('Log out')" color="neutral" variant="ghost" block @click="router.post('/logout')" />
    </div>
</template>
