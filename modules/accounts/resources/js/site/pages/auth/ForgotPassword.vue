<script setup lang="ts">
import { Link, useForm } from '@inertiajs/vue3';
import HoneypotFields from '@/site/components/HoneypotFields.vue';
import InputError from '@/site/components/InputError.vue';
import AuthLayout from '@/site/layouts/AuthLayout.vue';
import { Button } from '@/site/components/ui/button';
import { Input } from '@/site/components/ui/input';
import { Label } from '@/site/components/ui/label';
import { useI18n } from '@/shared/i18n';
import type { Honeypot } from '@/shared/types';

const { t } = useI18n();

const props = defineProps<{ honeypot: Honeypot }>();

const form = useForm({ email: '', website: '', form_token: props.honeypot.token });
</script>

<template>
    <AuthLayout :title="t(`Forgot your password?`)" :description="t(`We'll email you a link to choose a new one.`)">
        <form class="relative grid gap-4" @submit.prevent="form.post('/forgot-password')">
            <HoneypotFields v-model:trap="form.website" :field="honeypot.field" />

            <div class="grid gap-2">
                <Label for="email">{{ t(`Email`) }}</Label>
                <Input
                    id="email"
                    v-model="form.email"
                    type="email"
                    autocomplete="username"
                    required
                    autofocus
                    :aria-invalid="Boolean(form.errors.email)"
                />
                <InputError :message="form.errors.email" />
            </div>

            <Button type="submit" class="w-full" :disabled="form.processing">{{ t(`Email reset link`) }}</Button>
        </form>

        <template #footer>
            <Link prefetch href="/login" class="text-sm text-muted-foreground hover:text-foreground">{{
                t(`Back to log in`)
            }}</Link>
        </template>
    </AuthLayout>
</template>
