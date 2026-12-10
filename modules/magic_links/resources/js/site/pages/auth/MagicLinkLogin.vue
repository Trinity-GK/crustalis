<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import AuthLayout from '@/site/layouts/AuthLayout.vue';
import { Button } from '@/site/components/ui/button';
import { useI18n } from '@/shared/i18n';

const props = defineProps<{ token: string }>();

const { t } = useI18n();
const form = useForm({});
</script>

<template>
    <AuthLayout :title="t(`Log in`)" :description="t(`Press the button to finish signing in. The link works once.`)">
        <Button class="w-full" :disabled="form.processing" @click="form.post(`/login/link/${props.token}`)">
            {{ t(`Log in`) }}
        </Button>
    </AuthLayout>
</template>
