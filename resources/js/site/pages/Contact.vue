<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { ref } from 'vue';
import HoneypotFields from '@/site/components/HoneypotFields.vue';
import InputError from '@/site/components/InputError.vue';
import TurnstileWidget from '@/site/components/TurnstileWidget.vue';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { Button } from '@/site/components/ui/button';
import { Input } from '@/site/components/ui/input';
import { Label } from '@/site/components/ui/label';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { Honeypot } from '@/shared/types';

const props = defineProps<{ honeypot: Honeypot; turnstile: string | null }>();
const captcha = ref<InstanceType<typeof TurnstileWidget>>();
const { t } = useI18n();

// Precognition: each field is checked against the Rust rules (NewContactMessage) as it loses focus.
const form = useForm('post', route('contact_messages.store'), {
    name: '',
    email: '',
    message: '',
    website: '',
    form_token: props.honeypot.token,
    captcha: '',
});

function send(): void {
    form.submit({
        preserveScroll: true,
        onSuccess: () => form.reset('message'),
        onFinish: () => captcha.value?.reset(),
    });
}
</script>

<template>
    <SiteLayout :title="t('Contact')">
        <h1 class="mb-2 text-3xl font-semibold tracking-tight">{{ t('Contact') }}</h1>
        <p class="mb-8 max-w-xl text-muted-foreground">
            {{ t('Send us a message and we will get back to you by email.') }}
        </p>

        <form class="relative grid max-w-xl gap-5" novalidate @submit.prevent="send">
            <HoneypotFields v-model:trap="form.website" :field="honeypot.field" />

            <div class="grid gap-2">
                <Label for="name">{{ t('Name') }}</Label>
                <Input
                    id="name"
                    v-model="form.name"
                    autocomplete="name"
                    maxlength="120"
                    :aria-invalid="Boolean(form.errors.name)"
                    @blur="form.validate('name')"
                />
                <InputError :message="form.errors.name" />
            </div>

            <div class="grid gap-2">
                <Label for="email">{{ t('Email') }}</Label>
                <Input
                    id="email"
                    v-model="form.email"
                    type="email"
                    autocomplete="email"
                    maxlength="255"
                    :aria-invalid="Boolean(form.errors.email)"
                    @blur="form.validate('email')"
                />
                <InputError :message="form.errors.email" />
            </div>

            <div class="grid gap-2">
                <Label for="message">{{ t('Message') }}</Label>
                <textarea
                    id="message"
                    v-model="form.message"
                    rows="6"
                    maxlength="5000"
                    class="min-h-32 w-full rounded-md border border-input bg-transparent px-3 py-2 text-base shadow-xs outline-none focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50 aria-invalid:border-destructive md:text-sm"
                    :aria-invalid="Boolean(form.errors.message)"
                    @blur="form.validate('message')"
                />
                <InputError :message="form.errors.message" />
            </div>

            <div v-if="turnstile" class="grid gap-2">
                <TurnstileWidget ref="captcha" v-model="form.captcha" :site-key="turnstile" />
                <InputError :message="form.errors.captcha" />
            </div>

            <div>
                <Button type="submit" :disabled="form.processing">{{ t('Send message') }}</Button>
                <InputError :message="form.errors.form_token" class="mt-2" />
            </div>
        </form>
    </SiteLayout>
</template>
