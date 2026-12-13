<script setup lang="ts">
// A money field: an amount in the main unit (19.99) and a currency. The server keeps the amount in
// the currency's smallest unit, so a stored value is shown back in the main unit here.
import { computed } from 'vue';
import type { Money } from '@modules/pages/resources/js/admin/lib/content-fields';
import { CURRENCIES } from '@modules/pages/resources/js/places';
import { useI18n } from '@/shared/i18n';

defineProps<{ label: string; disabled?: boolean }>();
const value = defineModel<Money | null>({ required: true });

const { t } = useI18n();
const currencies = Object.keys(CURRENCIES);

const currency = computed(() => value.value?.currency ?? '');
const amount = computed(() => {
    const stored = value.value?.amount;
    if (typeof stored !== 'number') return stored ?? '';
    const digits = CURRENCIES[currency.value] ?? 2;
    return (stored / 10 ** digits).toFixed(digits);
});

function set(change: Money): void {
    value.value = { amount: amount.value, currency: currency.value, ...change };
}
</script>

<template>
    <div class="flex gap-2">
        <UInput
            :model-value="amount"
            inputmode="decimal"
            placeholder="19.99"
            :aria-label="t(label)"
            class="w-40"
            :disabled
            @update:model-value="(next: string) => set({ amount: next })"
        />
        <USelect
            :model-value="currency"
            :items="currencies"
            :placeholder="t('Currency')"
            :aria-label="t('Currency')"
            class="w-28"
            :disabled
            @update:model-value="(next: string) => set({ currency: next })"
        />
    </div>
</template>
