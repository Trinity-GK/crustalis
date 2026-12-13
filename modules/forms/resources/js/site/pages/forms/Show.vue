<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { ref } from 'vue';
import HoneypotFields from '@/site/components/HoneypotFields.vue';
import TurnstileWidget from '@/site/components/TurnstileWidget.vue';
import InputError from '@/site/components/InputError.vue';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { Button } from '@/site/components/ui/button';
import { Checkbox } from '@/site/components/ui/checkbox';
import { Input } from '@/site/components/ui/input';
import { Label } from '@/site/components/ui/label';
import { reach } from '@/shared/goals';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { FormField, Honeypot } from '@/shared/types';

type Answer = string | boolean;

// A form built under Admin → Forms. The server checks every answer against the same fields
// (modules/forms/src/site.rs) when it's sent.
const props = defineProps<{
    form: { name: string; slug: string; fields: FormField[]; successMessage: string };
    honeypot: Honeypot;
    turnstile: string | null;
}>();
const { t } = useI18n();
const sent = ref(false);
const captcha = ref<InstanceType<typeof TurnstileWidget>>();

function blank(): Record<string, Answer> {
    return Object.fromEntries(props.form.fields.map((field) => [field.key, field.kind === 'checkbox' ? false : '']));
}

const submission = useForm({
    values: blank(),
    website: '',
    form_token: props.honeypot.token,
    captcha: '',
});

function error(key: string): string | undefined {
    return (submission.errors as Record<string, string | undefined>)[`values.${key}`];
}

function send(): void {
    submission.post(route('forms.site.store', { slug: props.form.slug }), {
        preserveScroll: true,
        onSuccess: () => {
            sent.value = true;
            submission.values = blank();
            // A goal for analytics and experiments (resources/js/shared/goals.ts).
            reach(`form:${props.form.slug}`);
        },
        onFinish: () => captcha.value?.reset(),
    });
}

const inputClass =
    'w-full rounded-md border border-input bg-transparent px-3 py-2 text-base shadow-xs outline-none focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50 aria-invalid:border-destructive md:text-sm';
</script>

<template>
    <SiteLayout :title="form.name">
        <h1 class="mb-8 text-3xl font-semibold tracking-tight">{{ form.name }}</h1>

        <p v-if="sent" class="max-w-xl rounded-md border p-4" role="status">{{ form.successMessage }}</p>

        <form v-else class="relative grid max-w-xl gap-5" novalidate @submit.prevent="send">
            <HoneypotFields v-model:trap="submission.website" :field="honeypot.field" />

            <div v-for="field in form.fields" :key="field.key" class="grid gap-2">
                <div v-if="field.kind === 'checkbox'" class="flex items-center gap-2">
                    <Checkbox
                        :id="`field-${field.key}`"
                        :model-value="submission.values[field.key] as boolean"
                        :aria-invalid="Boolean(error(field.key))"
                        @update:model-value="(value) => (submission.values[field.key] = value === true)"
                    />
                    <Label :for="`field-${field.key}`">
                        {{ field.label }}<span v-if="field.required" aria-hidden="true"> *</span>
                    </Label>
                </div>
                <Label v-else :for="`field-${field.key}`">
                    {{ field.label }}<span v-if="field.required" aria-hidden="true"> *</span>
                </Label>

                <textarea
                    v-if="field.kind === 'longText'"
                    :id="`field-${field.key}`"
                    v-model="submission.values[field.key] as string"
                    rows="6"
                    maxlength="5000"
                    :required="field.required"
                    :class="['min-h-32', inputClass]"
                    :aria-invalid="Boolean(error(field.key))"
                />
                <select
                    v-else-if="field.kind === 'choice'"
                    :id="`field-${field.key}`"
                    v-model="submission.values[field.key] as string"
                    :required="field.required"
                    :class="['h-9', inputClass, 'py-1']"
                    :aria-invalid="Boolean(error(field.key))"
                >
                    <option value="">{{ t('Choose…') }}</option>
                    <option v-for="option in field.options" :key="option" :value="option">{{ option }}</option>
                </select>
                <Input
                    v-else-if="field.kind !== 'checkbox'"
                    :id="`field-${field.key}`"
                    v-model="submission.values[field.key] as string"
                    :type="field.kind === 'email' ? 'email' : field.kind === 'number' ? 'number' : 'text'"
                    :inputmode="field.kind === 'number' ? 'decimal' : undefined"
                    :autocomplete="field.kind === 'email' ? 'email' : undefined"
                    :maxlength="field.kind === 'number' ? undefined : 255"
                    :required="field.required"
                    :aria-invalid="Boolean(error(field.key))"
                />

                <p v-if="field.help" class="text-sm text-muted-foreground">{{ field.help }}</p>
                <InputError :message="error(field.key)" />
            </div>

            <div v-if="turnstile" class="grid gap-2">
                <TurnstileWidget ref="captcha" v-model="submission.captcha" :site-key="turnstile" />
                <InputError :message="submission.errors.captcha" />
            </div>

            <div>
                <Button type="submit" :disabled="submission.processing">{{ t('Send') }}</Button>
                <InputError :message="submission.errors.form_token" class="mt-2" />
            </div>
        </form>
    </SiteLayout>
</template>
