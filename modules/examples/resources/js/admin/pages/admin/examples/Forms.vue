<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import PageMeta from '@/admin/components/PageMeta.vue';
import ExampleSource from '../../../components/ExampleSource.vue';
import { route } from '@/shared/routes';

// Precognition: `useForm(method, url, data)` plus `form.validate(field)` on blur asks the server to
// check just that field against the Rust rules (`NewSignup`), without running the handler.
const form = useForm('post', route('examples.admin.signups.store'), {
    name: '',
    email: '',
    age: null as number | null,
    plan: 'starter',
    terms: false,
});

const plans = [
    { label: 'Starter', value: 'starter' },
    { label: 'Team', value: 'team' },
    { label: 'Enterprise', value: 'enterprise' },
];
</script>

<template>
    <PageMeta title="Example: live validation" />
    <div class="max-w-xl">
        <!-- novalidate: let the Rust rules answer, not the browser's built-in checks. -->
        <form class="space-y-5" novalidate @submit.prevent="form.submit({ preserveScroll: true })">
            <UFormField label="Name" name="name" required :error="form.errors.name">
                <UInput v-model="form.name" class="w-full" @blur="form.validate('name')" />
            </UFormField>
            <UFormField label="Email" name="email" required :error="form.errors.email">
                <UInput v-model="form.email" type="email" class="w-full" @blur="form.validate('email')" />
            </UFormField>
            <UFormField label="Age" name="age" required help="Between 13 and 120." :error="form.errors.age">
                <UInput v-model.number="form.age" type="number" class="w-40" @blur="form.validate('age')" />
            </UFormField>
            <UFormField label="Plan" name="plan" :error="form.errors.plan">
                <USelect v-model="form.plan" :items="plans" class="w-48" @update:model-value="form.validate('plan')" />
            </UFormField>
            <UFormField name="terms" :error="form.errors.terms">
                <UCheckbox
                    v-model="form.terms"
                    label="I accept the terms"
                    @update:model-value="form.validate('terms')"
                />
            </UFormField>
            <UButton type="submit" label="Check" :loading="form.processing" />
        </form>
        <ExampleSource
            :files="[
                'modules/examples/src/admin/signups.rs        (NewSignup: the only copy of the rules)',
                'modules/examples/src/lib.rs                  (.middleware(precognitive) on the POST route)',
                'modules/examples/resources/js/admin/pages/admin/examples/Forms.vue',
            ]"
        />
    </div>
</template>
