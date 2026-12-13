<script setup lang="ts">
// An address field on its item's page with the maps module: the address, and a map of it once it
// has been put on the map in the editor.
import ShownAddress, { type ShownAddressValue } from '@modules/pages/resources/js/site/components/ShownAddress.vue';
import type { ShownField } from '@/shared/types';
import MapOf from '../MapOf.vue';

const props = defineProps<{ field: ShownField }>();
const address = props.field.value as ShownAddressValue;
</script>

<template>
    <div class="grid gap-4 md:grid-cols-3">
        <ShownAddress :address />
        <MapOf
            v-if="typeof address.lat === 'number' && typeof address.lng === 'number'"
            class="md:col-span-2"
            :marker="{
                name: address.lines[0] ?? '',
                address: address.lines.slice(1).join(', '),
                lat: address.lat,
                lng: address.lng,
            }"
        />
    </div>
</template>
