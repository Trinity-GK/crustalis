<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import InputError from '@/site/components/InputError.vue';
import SettingsLayout from '@/site/layouts/SettingsLayout.vue';
import { Button } from '@/site/components/ui/button';
import { Input } from '@/site/components/ui/input';
import { Label } from '@/site/components/ui/label';
import { useI18n } from '@/shared/i18n';

const { t } = useI18n();

const form = useForm({ current_password: '', password: '', password_confirmation: '' });

function submit(): void {
    form.put('/settings/password', { preserveScroll: true, onFinish: () => form.reset() });
}
</script>

<template>
    <SettingsLayout :title="t(`Password`)" :description="t(`Changing it signs you out on every other device.`)">
        <form class="grid gap-5" @submit.prevent="submit">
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
                <InputError :message="form.errors.current_password" />
            </div>

            <div class="grid gap-2">
                <Label for="password">{{ t(`New password`) }}</Label>
                <Input
                    id="password"
                    v-model="form.password"
                    type="password"
                    autocomplete="new-password"
                    required
                    :aria-invalid="Boolean(form.errors.password)"
                />
                <p class="text-xs text-muted-foreground">
                    {{ t(`At least 12 characters, with upper and lower case letters and a number.`) }}
                </p>
                <InputError :message="form.errors.password" />
            </div>

            <div class="grid gap-2">
                <Label for="password_confirmation">{{ t(`Confirm new password`) }}</Label>
                <Input
                    id="password_confirmation"
                    v-model="form.password_confirmation"
                    type="password"
                    autocomplete="new-password"
                    required
                />
            </div>

            <div>
                <Button type="submit" :disabled="form.processing">{{ t(`Update password`) }}</Button>
            </div>
        </form>
    </SettingsLayout>
</template>
