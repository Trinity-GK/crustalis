<script setup lang="ts">
// A date or time as a <time> element, so browsers, assistive technology and search engines can read
// the value behind the text. By default it's a moment in the viewer's own time zone: the server
// doesn't know that zone, so it renders the time in UTC (labelled), and the browser swaps in local
// time once the page is running. With `utc`, the text is the same everywhere: for dates without a
// time of day (a field's date) and for text that mustn't change after the server renders it.
import { computed } from 'vue';
import ClientOnly from '@/shared/components/ClientOnly.vue';
import { formatDate, plainSpaces, useI18n } from '@/shared/i18n';

const props = withDefaults(defineProps<{ value: string; options?: Intl.DateTimeFormatOptions; utc?: boolean }>(), {
    options: () => ({ dateStyle: 'medium', timeStyle: 'short' }),
    utc: false,
});

const { locale } = useI18n();

// A plain date stays one; anything else is written the way HTML expects (at most milliseconds).
const machine = computed(() => {
    if (/^\d{4}-\d{2}-\d{2}$/.test(props.value)) return props.value;
    const date = new Date(props.value);
    return Number.isNaN(date.getTime()) ? props.value : date.toISOString();
});

function local(): string {
    return plainSpaces(new Intl.DateTimeFormat(locale.value, props.options).format(new Date(props.value)));
}
</script>

<template>
    <time :datetime="machine">
        <template v-if="utc">{{ formatDate(value, locale, options) }}</template>
        <!-- Intl can't combine dateStyle/timeStyle with timeZoneName, so the zone is spelled out. -->
        <ClientOnly v-else>
            <template #default>{{ local() }}</template>
            <template #fallback>{{ formatDate(value, locale, options) }} UTC</template>
        </ClientOnly>
    </time>
</template>
