<script setup lang="ts">
import PageMeta from '@/admin/components/PageMeta.vue';
import { useForm } from '@inertiajs/vue3';
import { useI18n } from '@/shared/i18n';

const props = defineProps<{ token: string }>();

const form = useForm({});

const { t } = useI18n();
</script>

<template>
    <PageMeta :title="t('Sign in')" :description="t('Press the button to finish signing in. The link works once.')" />
    <UButton :label="t('Sign in')" block :loading="form.processing" @click="form.post(`/login/link/${props.token}`)" />
</template>
