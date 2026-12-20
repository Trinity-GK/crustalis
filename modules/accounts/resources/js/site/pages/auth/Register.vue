<script setup lang="ts">
import { Link, useForm } from '@inertiajs/vue3';
import { ref } from 'vue';
import HoneypotFields from '@/site/components/HoneypotFields.vue';
import InputError from '@/site/components/InputError.vue';
import ModuleLoginOptions from '@/site/components/ModuleLoginOptions.vue';
import TurnstileWidget from '@/site/components/TurnstileWidget.vue';
import AuthLayout from '@/site/layouts/AuthLayout.vue';
import { Button } from '@/site/components/ui/button';
import { Checkbox } from '@/site/components/ui/checkbox';
import { Input } from '@/site/components/ui/input';
import { Label } from '@/site/components/ui/label';
import { useI18n } from '@/shared/i18n';
import type { Honeypot } from '@/shared/types';

const { t } = useI18n();

// What switched-on modules offer at sign-up (AccountHooks::account_choices), such as the newsletter: never ticked for them.
const props = defineProps<{
    honeypot: Honeypot;
    turnstile: string | null;
    choices: { key: string; label: string; on: boolean }[];
}>();
const captcha = ref<InstanceType<typeof TurnstileWidget>>();

const form = useForm({
    name: '',
    email: '',
    password: '',
    password_confirmation: '',
    website: '',
    form_token: props.honeypot.token,
    captcha: '',
    choices: [] as string[],
});

function submit(): void {
    form.post('/register', {
        onFinish: () => {
            form.reset('password', 'password_confirmation');
            captcha.value?.reset();
        },
    });
}
</script>

<template>
    <AuthLayout :title="t(`Create an account`)" :description="t(`It takes less than a minute.`)">
        <form class="relative grid gap-4" @submit.prevent="submit">
            <HoneypotFields v-model:trap="form.website" :field="honeypot.field" />

            <div class="grid gap-2">
                <Label for="name">{{ t(`Name`) }}</Label>
                <Input
                    id="name"
                    v-model="form.name"
                    autocomplete="name"
                    maxlength="255"
                    required
                    autofocus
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
            </div>

            <div class="grid gap-2">
                <Label for="password">{{ t(`Password`) }}</Label>
                <Input
                    id="password"
                    v-model="form.password"
                    type="password"
                    autocomplete="new-password"
                    minlength="12"
                    required
                    :aria-invalid="Boolean(form.errors.password)"
                />
                <p class="text-xs text-muted-foreground">
                    {{ t(`At least 12 characters, with upper and lower case letters and a number.`) }}
                </p>
                <InputError :message="form.errors.password" />
            </div>

            <div class="grid gap-2">
                <Label for="password_confirmation">{{ t(`Confirm password`) }}</Label>
                <Input
                    id="password_confirmation"
                    v-model="form.password_confirmation"
                    type="password"
                    autocomplete="new-password"
                    required
                />
            </div>

            <Label v-for="choice in choices" :key="choice.key" class="font-normal">
                <Checkbox
                    :model-value="form.choices.includes(choice.key)"
                    @update:model-value="
                        (ticked: boolean | 'indeterminate') =>
                            (form.choices =
                                ticked === true
                                    ? [...form.choices, choice.key]
                                    : form.choices.filter((key) => key !== choice.key))
                    "
                />
                {{ choice.label }}
            </Label>

            <div v-if="turnstile" class="grid gap-2">
                <TurnstileWidget ref="captcha" v-model="form.captcha" :site-key="turnstile" />
                <InputError :message="form.errors.captcha" />
            </div>

            <Button type="submit" class="w-full" :disabled="form.processing">{{ t(`Create account`) }}</Button>
        </form>

        <ModuleLoginOptions on="register" />

        <template #footer>
            <p class="text-sm text-muted-foreground">
                {{ t(`Already have an account?`) }}
                <Link prefetch href="/login" class="font-medium text-primary hover:underline">{{ t(`Log in`) }}</Link>
            </p>
        </template>
    </AuthLayout>
</template>
