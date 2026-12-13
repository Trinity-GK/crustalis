<script setup lang="ts">
// An address field on the site: its lines in its country's order (worked out on the server,
// modules/pages/src/support/postal.rs), and the country's name when it isn't the site's.
import { countryName } from '@modules/pages/resources/js/places';
import { useI18n } from '@/shared/i18n';

defineProps<{ address: ShownAddressValue }>();

export type ShownAddressValue = { lines: string[]; country: string | null; lat?: number | null; lng?: number | null };

const { locale } = useI18n();
</script>

<template>
    <address class="not-italic">
        <span v-for="(line, index) in address.lines" :key="index" class="block">{{ line }}</span>
        <span v-if="address.country" class="block">{{ countryName(address.country, locale) }}</span>
    </address>
</template>
