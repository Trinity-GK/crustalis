<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import InputError from '@/site/components/InputError.vue';
import AuthLayout from '@/site/layouts/AuthLayout.vue';
import { Button } from '@/site/components/ui/button';
import { Input } from '@/site/components/ui/input';
import { Label } from '@/site/components/ui/label';
import { useI18n } from '@/shared/i18n';

const { t } = useI18n();
const form = useForm({ password: '' });
</script>

<template>
    <AuthLayout
        :title="t(`Confirm your password`)"
        :description="
            t(`This is a sensitive action. Confirm your password to continue; we won't ask again for a few hours.`)
        "
    >
        <form class="grid gap-4" @submit.prevent="form.post('/confirm-password', { onFinish: () => form.reset() })">
            <div class="grid gap-2">
                <Label for="password">{{ t(`Password`) }}</Label>
                <Input
                    id="password"
                    v-model="form.password"
                    type="password"
                    autocomplete="current-password"
                    required
                    autofocus
                    :aria-invalid="Boolean(form.errors.password)"
                />
                <InputError :message="form.errors.password" />
            </div>

            <Button type="submit" class="w-full" :disabled="form.processing">{{ t(`Confirm`) }}</Button>
        </form>
    </AuthLayout>
</template>
