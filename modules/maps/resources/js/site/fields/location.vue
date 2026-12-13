<script setup lang="ts">
// A location field on its item's page (the pages module's TypeFields.vue hands it here): the
// place's name and address, and a map of it.
import { computed } from 'vue';
import { useI18n } from '@/shared/i18n';
import type { ShownField } from '@/shared/types';
import MapOf from '../MapOf.vue';

const props = defineProps<{ field: ShownField }>();

const { t } = useI18n();
const place = computed(() => props.field.value as { name?: string; address?: string; lat: number; lng: number });
</script>

<template>
    <div class="grid gap-4 md:grid-cols-3">
        <address class="not-italic">
            <span v-if="place.name" class="block font-medium">{{ place.name }}</span>
            <span v-if="place.address" class="block whitespace-pre-line">{{ place.address }}</span>
        </address>
        <MapOf
            class="md:col-span-2"
            :marker="{
                name: place.name ?? place.address ?? t('Place'),
                address: place.address,
                lat: place.lat,
                lng: place.lng,
            }"
        />
    </div>
</template>
