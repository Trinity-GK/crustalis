<script setup lang="ts">
import { router, useForm, usePage } from '@inertiajs/vue3';
import AuthLayout from '@/site/layouts/AuthLayout.vue';
import { Button } from '@/site/components/ui/button';
import { useI18n } from '@/shared/i18n';

defineProps<{ email: string }>();

const page = usePage();
const { t } = useI18n();
const form = useForm({});
</script>

<template>
    <AuthLayout
        :title="t(`Confirm your email address`)"
        :description="t(`We sent a link to :email. Open it to finish setting up your account.`, { email })"
    >
        <div class="grid gap-3">
            <Button class="w-full" :disabled="form.processing" @click="form.post('/verify-email')">
                {{ t(`Send a new link`) }}
            </Button>
            <Button v-if="page.props.accountPages" variant="ghost" class="w-full" as-child>
                <a href="/settings/profile">{{ t(`Wrong address? Change it`) }}</a>
            </Button>
            <Button variant="ghost" class="w-full" @click="router.post('/logout')">{{ t(`Log out`) }}</Button>
        </div>
    </AuthLayout>
</template>
