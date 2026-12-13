<script setup lang="ts">
// The editor's input for an address field with the maps module: the pages module's address inputs,
// and a map to put the address on, so the site shows it on a map and lists it in map blocks.
// "Put it on the map" looks the address up on the server; the pin can then be dragged.
import { usePage } from '@inertiajs/vue3';
import { computed, nextTick, onBeforeUnmount, ref } from 'vue';
import AddressInput from '@modules/pages/resources/js/admin/components/AddressInput.vue';
import type { Address } from '@modules/pages/resources/js/admin/lib/content-fields';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { ContentField, MapPlace } from '@/shared/types';
import { type Drawn, type Tiles, canDraw, draw } from '../../map';

defineProps<{ field: ContentField; disabled?: boolean }>();
const value = defineModel<unknown>({ required: true });

const page = usePage();
const { t, locale } = useI18n();
const tiles = computed(() => page.props.modules.maps as Tiles | undefined);
const canvas = ref<HTMLElement>();
const searching = ref(false);
const notFound = ref(false);
let drawn: Drawn | undefined;

const address = computed<Address | null>({
    get: () => (value.value && typeof value.value === 'object' ? (value.value as Address) : null),
    set: (next) => (value.value = next),
});
const placed = computed(() => {
    const lat = Number(address.value?.lat);
    const lng = Number(address.value?.lng);
    return address.value?.lat !== undefined && address.value?.lat !== '' && Number.isFinite(lat) && Number.isFinite(lng)
        ? { lat, lng }
        : null;
});

async function show(): Promise<void> {
    await nextTick();
    if (!canvas.value || !canDraw(tiles.value) || !placed.value) return;
    if (drawn) {
        drawn.move(placed.value.lat, placed.value.lng);
        return;
    }
    drawn = await draw(canvas.value, tiles.value, [{ name: address.value?.street ?? '', ...placed.value }], {
        lang: locale.value,
        onPick: (lat, lng) => (address.value = { ...address.value, lat, lng }),
    });
}

/** Looks the address up on the server and puts it on the map. */
async function find(): Promise<void> {
    const parts = address.value ?? {};
    const q = [parts.street, parts.postal_code, parts.city, parts.region, parts.country].filter(Boolean).join(', ');
    if (!q) return;
    searching.value = true;
    notFound.value = false;
    try {
        const response = await fetch(`${route('maps.places.search')}?${new URLSearchParams({ q })}`, {
            headers: { accept: 'application/json' },
        });
        const hit = response.ok ? ((await response.json()) as { places: MapPlace[] }).places[0] : undefined;
        if (!hit) {
            notFound.value = true;
            return;
        }
        address.value = { ...address.value, lat: hit.lat, lng: hit.lng };
        await show();
    } finally {
        searching.value = false;
    }
}

function forget(): void {
    const { lat: _lat, lng: _lng, ...rest } = address.value ?? {};
    address.value = rest;
    drawn?.map.remove();
    drawn = undefined;
}

void show();
onBeforeUnmount(() => drawn?.map.remove());
</script>

<template>
    <div class="flex flex-col gap-2">
        <AddressInput v-model="address" :disabled />
        <div class="flex flex-wrap items-center gap-2">
            <UButton
                size="xs"
                variant="outline"
                color="neutral"
                icon="i-lucide-map-pin"
                :label="placed ? t('Find it on the map again') : t('Put it on the map')"
                :loading="searching"
                :disabled
                @click="find"
            />
            <UButton
                v-if="placed"
                size="xs"
                variant="ghost"
                color="neutral"
                icon="i-lucide-x"
                :label="t('Take it off the map')"
                :disabled
                @click="forget"
            />
            <span v-if="notFound" class="text-xs text-muted">{{ t('No places found.') }}</span>
        </div>
        <div
            v-if="placed && canDraw(tiles)"
            ref="canvas"
            class="h-60 overflow-hidden rounded-md border border-default"
            role="region"
            :aria-label="t('Map: click it or drag the pin to move the place')"
        />
    </div>
</template>
