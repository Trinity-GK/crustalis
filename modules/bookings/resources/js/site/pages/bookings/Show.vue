<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import HoneypotFields from '@/site/components/HoneypotFields.vue';
import InputError from '@/site/components/InputError.vue';
import { Button } from '@/site/components/ui/button';
import { Input } from '@/site/components/ui/input';
import { Label } from '@/site/components/ui/label';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { useI18n } from '@/shared/i18n';
import type { Honeypot } from '@/shared/types';
import SlotPicker from '../../SlotPicker.vue';

// Server side: modules/bookings/src/site.rs `show` and `store`.
const props = defineProps<{
    service: {
        name: string;
        slug: string;
        description: string;
        minutes: number;
        timeZone: string;
        needsConfirmation: boolean;
    };
    week: { from: string; previous: string | null; next: string | null; slots: string[] };
    honeypot: Honeypot;
    /** Whether the site sends texts, so a reminder by text can be offered. */
    texts: boolean;
    signedIn: { name: string; email: string } | null;
}>();

const { t } = useI18n();

const form = useForm({
    starts: '',
    name: props.signedIn?.name ?? '',
    email: props.signedIn?.email ?? '',
    notes: '',
    phone: '',
    website: '',
    form_token: props.honeypot.token,
});

function book(): void {
    form.post(`/bookings/${props.service.slug}`, { preserveScroll: 'errors' });
}
</script>

<template>
    <SiteLayout :title="service.name">
        <h1 class="text-3xl font-semibold tracking-tight">{{ service.name }}</h1>
        <p class="mt-1 text-muted-foreground">{{ t(':count minutes', { count: String(service.minutes) }) }}</p>
        <p v-if="service.description" class="mt-4 max-w-2xl">{{ service.description }}</p>

        <form class="relative mt-8 grid max-w-2xl gap-6" novalidate @submit.prevent="book">
            <HoneypotFields v-model:trap="form.website" :field="honeypot.field" />
            <section aria-labelledby="booking-time">
                <h2 id="booking-time" class="mb-3 text-xl font-semibold">{{ t('Choose a time') }}</h2>
                <SlotPicker
                    v-model="form.starts"
                    :week="week"
                    :service-zone="service.timeZone"
                    :address="`/bookings/${service.slug}`"
                />
                <InputError :message="form.errors.starts" />
            </section>
            <section class="grid gap-4" aria-labelledby="booking-you">
                <h2 id="booking-you" class="text-xl font-semibold">{{ t('Your details') }}</h2>
                <div class="grid gap-2">
                    <Label for="booking-name">{{ t('Name') }}</Label>
                    <Input
                        id="booking-name"
                        v-model="form.name"
                        autocomplete="name"
                        maxlength="120"
                        :aria-invalid="Boolean(form.errors.name)"
                    />
                    <InputError :message="form.errors.name" />
                </div>
                <div class="grid gap-2">
                    <Label for="booking-email">{{ t('Email') }}</Label>
                    <Input
                        id="booking-email"
                        v-model="form.email"
                        type="email"
                        autocomplete="email"
                        maxlength="255"
                        :aria-invalid="Boolean(form.errors.email)"
                    />
                    <InputError :message="form.errors.email" />
                </div>
                <div v-if="texts" class="grid gap-2">
                    <Label for="booking-phone">{{ t('Mobile number for a reminder by text (optional)') }}</Label>
                    <Input
                        id="booking-phone"
                        v-model="form.phone"
                        type="tel"
                        autocomplete="tel"
                        maxlength="30"
                        placeholder="+31 6 1234 5678"
                        :aria-invalid="Boolean(form.errors.phone)"
                    />
                    <InputError :message="form.errors.phone" />
                </div>
                <div class="grid gap-2">
                    <Label for="booking-notes">{{ t('Anything we should know? (optional)') }}</Label>
                    <textarea
                        id="booking-notes"
                        v-model="form.notes"
                        rows="3"
                        maxlength="1000"
                        class="w-full rounded-md border border-input bg-transparent px-3 py-2 text-base shadow-xs md:text-sm"
                    />
                    <InputError :message="form.errors.notes" />
                </div>
            </section>
            <InputError :message="form.errors.form_token" />
            <p v-if="service.needsConfirmation" class="text-sm text-muted-foreground">
                {{ t('We confirm each booking by email.') }}
            </p>
            <div>
                <Button type="submit" :disabled="form.processing || !form.starts">{{ t('Book') }}</Button>
            </div>
        </form>
    </SiteLayout>
</template>
