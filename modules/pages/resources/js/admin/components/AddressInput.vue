<script setup lang="ts">
// An address field's parts. The maps module's own address input adds a map to this.
import { computed } from 'vue';
import type { Address } from '@modules/pages/resources/js/admin/lib/content-fields';
import { COUNTRIES, countryName } from '@modules/pages/resources/js/places';
import { useI18n } from '@/shared/i18n';

defineProps<{ disabled?: boolean }>();
const value = defineModel<Address | null>({ required: true });

const { t, locale } = useI18n();
const address = computed<Address>(() => value.value ?? {});
const countries = computed(() =>
    COUNTRIES.map((code): { value: string; label: string } => ({
        value: code,
        label: countryName(code, locale.value),
    })).sort((a, b) => a.label.localeCompare(b.label, locale.value)),
);

function set(change: Address): void {
    value.value = { ...address.value, ...change };
}
</script>

<template>
    <div class="grid gap-2 sm:grid-cols-6">
        <UTextarea
            :model-value="address.street ?? ''"
            :placeholder="t('Street and number')"
            :aria-label="t('Street and number')"
            :rows="2"
            autoresize
            maxlength="300"
            class="sm:col-span-6"
            :disabled
            @update:model-value="(next: string) => set({ street: next })"
        />
        <UInput
            :model-value="address.postal_code ?? ''"
            :placeholder="t('Postal code')"
            :aria-label="t('Postal code')"
            maxlength="20"
            class="sm:col-span-2"
            :disabled
            @update:model-value="(next: string) => set({ postal_code: next })"
        />
        <UInput
            :model-value="address.city ?? ''"
            :placeholder="t('City')"
            :aria-label="t('City')"
            maxlength="100"
            class="sm:col-span-4"
            :disabled
            @update:model-value="(next: string) => set({ city: next })"
        />
        <UInput
            :model-value="address.region ?? ''"
            :placeholder="t('Region or state')"
            :aria-label="t('Region or state')"
            maxlength="100"
            class="sm:col-span-3"
            :disabled
            @update:model-value="(next: string) => set({ region: next })"
        />
        <USelectMenu
            :model-value="address.country ?? undefined"
            :items="countries"
            value-key="value"
            :placeholder="t('Country')"
            :aria-label="t('Country')"
            class="sm:col-span-3"
            :disabled
            @update:model-value="(next: string) => set({ country: next })"
        />
    </div>
</template>
