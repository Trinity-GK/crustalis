<script setup lang="ts">
// A date and time in the visitor's own time zone. The server doesn't know that zone, so it renders the
// time in UTC (labelled), and the browser swaps in local time once the page is running.
import ClientOnly from '@/shared/components/ClientOnly.vue';
import { formatDate, useI18n } from '@/shared/i18n';

const props = withDefaults(defineProps<{ value: string; options?: Intl.DateTimeFormatOptions }>(), {
    options: () => ({ dateStyle: 'medium', timeStyle: 'short' }),
});

const { locale } = useI18n();

function local(): string {
    return new Intl.DateTimeFormat(locale.value, props.options).format(new Date(props.value));
}
</script>

<template>
    <time :datetime="value">
        <ClientOnly>
            {{ local() }}
            <!-- Intl can't combine dateStyle/timeStyle with timeZoneName, so the zone is spelled out. -->
            <template #fallback>{{ formatDate(value, locale, options) }} UTC</template>
        </ClientOnly>
    </time>
</template>
