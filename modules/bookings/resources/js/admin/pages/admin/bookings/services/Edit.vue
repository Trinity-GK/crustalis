<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import HoursInput from '@modules/pages/resources/js/admin/components/HoursInput.vue';
import type { Hours } from '@modules/pages/resources/js/admin/lib/content-fields';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import { useI18n } from '@/shared/i18n';

// Server side: modules/bookings/src/admin/services.rs `create`, `edit`, `store` and `update`.
type Service = {
    name: string;
    slug: string;
    description: string;
    length_minutes: number;
    gap_minutes: number;
    hours: Hours | null;
    time_zone: string;
    days_ahead: number;
    notice_minutes: number;
    needs_confirmation: boolean;
    active: boolean;
};
const props = defineProps<{ service: Service; id: number | null; zones: { value: string; label: string }[] }>();

const { t } = useI18n();

const form = useForm(
    props.id ? 'put' : 'post',
    props.id ? `/admin/bookings/services/${props.id}` : '/admin/bookings/services',
    { ...props.service },
);

/** Suggests an address from the name while it's new. */
function named(): void {
    if (props.id || form.slug) return;
    form.slug = form.name
        .toLowerCase()
        .normalize('NFKD')
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-+|-+$/g, '')
        .slice(0, 80);
}

useUnsavedChanges(form);
</script>

<template>
    <PageMeta :title="id ? t('Edit :name', { name: service.name }) : t('Add service')" />

    <form class="max-w-3xl space-y-5" @submit.prevent="form.submit({ preserveScroll: true })">
        <UFormField :label="t('Name')" name="name" required :error="form.errors.name">
            <UInput v-model="form.name" class="w-full" maxlength="120" @blur="named" />
        </UFormField>
        <UFormField
            :label="t('Address')"
            name="slug"
            required
            :help="`/bookings/${form.slug}`"
            :error="form.errors.slug"
        >
            <UInput v-model="form.slug" class="w-full font-mono" maxlength="80" />
        </UFormField>
        <UFormField :label="t('Description')" name="description" :error="form.errors.description">
            <UTextarea v-model="form.description" class="w-full" :rows="3" maxlength="2000" />
        </UFormField>

        <div class="grid gap-5 sm:grid-cols-2">
            <UFormField
                :label="t('Length (minutes)')"
                name="length_minutes"
                required
                :error="form.errors.length_minutes"
            >
                <UInputNumber v-model="form.length_minutes" :min="5" :max="1440" :step="5" />
            </UFormField>
            <UFormField
                :label="t('Gap between bookings (minutes)')"
                name="gap_minutes"
                :help="t('Kept free before and after each booking.')"
                :error="form.errors.gap_minutes"
            >
                <UInputNumber v-model="form.gap_minutes" :min="0" :max="720" :step="5" />
            </UFormField>
            <UFormField
                :label="t('Bookable up to (days ahead)')"
                name="days_ahead"
                required
                :error="form.errors.days_ahead"
            >
                <UInputNumber v-model="form.days_ahead" :min="1" :max="365" />
            </UFormField>
            <UFormField
                :label="t('Notice needed (minutes)')"
                name="notice_minutes"
                :help="t('How long before a time it can still be booked.')"
                :error="form.errors.notice_minutes"
            >
                <UInputNumber v-model="form.notice_minutes" :min="0" :max="10080" :step="15" />
            </UFormField>
        </div>

        <UFormField :label="t('Time zone')" name="time_zone" required :error="form.errors.time_zone">
            <USelectMenu v-model="form.time_zone" :items="zones" value-key="value" class="w-72" />
        </UFormField>

        <UFormField
            :label="t('Times it can be booked')"
            name="hours"
            required
            :help="t('Dates without times are closed days.')"
            :error="form.errors.hours"
        >
            <HoursInput v-model="form.hours" />
        </UFormField>

        <USwitch
            v-model="form.needs_confirmation"
            :label="t('Staff confirm each booking')"
            :description="t('Bookings hold their time but count once confirmed in Admin → Bookings.')"
        />
        <USwitch v-model="form.active" :label="t('Open for bookings')" />

        <div class="flex gap-2">
            <UButton type="submit" :label="id ? t('Save') : t('Add service')" :loading="form.processing" />
            <UButton :label="t('Back')" color="neutral" variant="ghost" to="/admin/bookings/services" />
        </div>
    </form>
</template>
