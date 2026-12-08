<script setup lang="ts">
import { Link, useForm } from '@inertiajs/vue3';
import InputError from '@/site/components/InputError.vue';
import SettingsLayout from '@/site/layouts/SettingsLayout.vue';
import { Button } from '@/site/components/ui/button';
import { Input } from '@/site/components/ui/input';
import { Label } from '@/site/components/ui/label';
import type { User } from '@/shared/types';
import { useI18n } from '@/shared/i18n';

const { t } = useI18n();

const props = defineProps<{ user: User }>();

const form = useForm({ name: props.user.name, email: props.user.email, current_password: '' });

function submit(): void {
    form.put('/settings/profile', { preserveScroll: true, onFinish: () => form.reset('current_password') });
}
</script>

<template>
    <SettingsLayout :title="t(`Profile`)" :description="t(`Your name and the email address you sign in with.`)">
        <form class="grid gap-5" @submit.prevent="submit">
            <div class="grid gap-2">
                <Label for="name">{{ t(`Name`) }}</Label>
                <Input
                    id="name"
                    v-model="form.name"
                    autocomplete="name"
                    maxlength="255"
                    required
                    :aria-invalid="Boolean(form.errors.name)"
                />
                <InputError :message="form.errors.name" />
            </div>

            <div class="grid gap-2">
                <Label for="email">{{ t(`Email`) }}</Label>
                <Input
                    id="email"
                    v-model="form.email"
                    type="email"
                    autocomplete="username"
                    maxlength="255"
                    required
                    :aria-invalid="Boolean(form.errors.email)"
                />
                <InputError :message="form.errors.email" />
                <p v-if="!user.email_verified_at" class="text-sm text-muted-foreground">
                    {{ t(`This address isn't confirmed yet.`) }}
                    <Link href="/verify-email" class="text-primary underline-offset-4 hover:underline">{{
                        t(`Confirm it`)
                    }}</Link>
                </p>
            </div>

            <div class="grid gap-2">
                <Label for="current_password">{{ t(`Current password`) }}</Label>
                <Input
                    id="current_password"
                    v-model="form.current_password"
                    type="password"
                    autocomplete="current-password"
                    required
                    :aria-invalid="Boolean(form.errors.current_password)"
                />
                <p class="text-xs text-muted-foreground">{{ t(`Required to confirm changes to your account.`) }}</p>
                <InputError :message="form.errors.current_password" />
            </div>

            <div>
                <Button type="submit" :disabled="form.processing">{{ t(`Save changes`) }}</Button>
            </div>
        </form>
    </SettingsLayout>
</template>
