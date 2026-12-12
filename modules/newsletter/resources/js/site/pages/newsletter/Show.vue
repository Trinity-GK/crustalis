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

// Sign-up for the newsletter module (modules/newsletter/src/site.rs). Nothing is sent until the
// address is confirmed from the email.
const props = defineProps<{ source: string; tag: string | null; honeypot: Honeypot; turnstile: string | null }>();
const captcha = ref<InstanceType<typeof TurnstileWidget>>();
const sent = ref(false);
const { t } = useI18n();

const form = useForm({
    email: '',
    source: props.source,
    tag: props.tag ?? '',
    website: '',
    form_token: props.honeypot.token,
    captcha: '',
});

function send(): void {
    form.post(route('newsletter.site.store'), {
        preserveScroll: true,
        onSuccess: () => {
            sent.value = true;
            form.reset('email');
        },
        onFinish: () => captcha.value?.reset(),
    });
}
</script>

<template>
    <SiteLayout :title="t('Newsletter')">
        <h1 class="mb-2 text-3xl font-semibold tracking-tight">{{ t('Newsletter') }}</h1>
        <p class="mb-8 max-w-xl text-muted-foreground">
            {{
                t(
                    'Get our news by email. We only use your address for the newsletter, and every email has a link to unsubscribe.',
                )
            }}
        </p>

        <p v-if="sent" class="max-w-xl rounded-md border p-4" role="status">
            {{ t('Almost done: check your inbox for the confirmation link.') }}
        </p>

        <form v-else class="relative grid max-w-xl gap-5" novalidate @submit.prevent="send">
            <HoneypotFields v-model:trap="form.website" :field="honeypot.field" />

            <div class="grid gap-2">
                <Label for="email">{{ t('Email address') }}</Label>
                <Input
                    id="email"
                    v-model="form.email"
                    type="email"
                    autocomplete="email"
                    maxlength="255"
                    required
                    :aria-invalid="Boolean(form.errors.email)"
                />
                <InputError :message="form.errors.email" />
            </div>

            <div v-if="turnstile" class="grid gap-2">
                <TurnstileWidget ref="captcha" v-model="form.captcha" :site-key="turnstile" />
                <InputError :message="form.errors.captcha" />
            </div>

            <div>
                <Button type="submit" :disabled="form.processing">{{ t('Subscribe') }}</Button>
                <InputError :message="form.errors.form_token" class="mt-2" />
            </div>
        </form>
    </SiteLayout>
</template>
