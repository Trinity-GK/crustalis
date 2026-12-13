<script setup lang="ts">
// The editor's input for a location field (inside the entry's form, so it has no form of its own) (the pages module's ContentFieldInput.vue hands it
// here): type an address to find it (looked up on the server, never from the browser), then click
// the map or drag the pin to put it exactly. Name, address and coordinates can be typed too.
import { usePage } from '@inertiajs/vue3';
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { ContentField, MapPlace } from '@/shared/types';
import { type Drawn, type Tiles, canDraw, draw } from '../../map';

type Place = { lat?: number | string; lng?: number | string; name?: string; address?: string };

defineProps<{ field: ContentField; disabled?: boolean }>();
const value = defineModel<unknown>({ required: true });

const page = usePage();
const { t, locale } = useI18n();
const tiles = computed(() => page.props.modules.maps as Tiles | undefined);
const query = ref('');
const found = ref<MapPlace[] | null>(null);
const searching = ref(false);
const canvas = ref<HTMLElement>();
let drawn: Drawn | undefined;

const place = computed<Place>(() =>
    value.value && typeof value.value === 'object' && !Array.isArray(value.value) ? (value.value as Place) : {},
);

function coordinates(): [number, number] | null {
    const lat = Number(place.value.lat);
    const lng = Number(place.value.lng);
    const given =
        place.value.lat !== undefined &&
        place.value.lat !== '' &&
        place.value.lng !== undefined &&
        place.value.lng !== '';
    return given && Number.isFinite(lat) && Number.isFinite(lng) ? [lat, lng] : null;
}

function set(change: Place): void {
    value.value = { ...place.value, ...change };
}

async function search(): Promise<void> {
    if (query.value.trim().length < 3) return;
    searching.value = true;
    try {
        const response = await fetch(`${route('maps.places.search')}?${new URLSearchParams({ q: query.value })}`, {
            headers: { accept: 'application/json' },
        });
        found.value = response.ok ? ((await response.json()) as { places: MapPlace[] }).places : [];
    } finally {
        searching.value = false;
    }
}

function choose(hit: MapPlace): void {
    set({ name: hit.name, address: hit.address, lat: hit.lat, lng: hit.lng });
    drawn?.move(hit.lat, hit.lng);
    found.value = null;
    query.value = '';
}

function clear(): void {
    value.value = null;
}

onMounted(async () => {
    if (!canvas.value || !canDraw(tiles.value)) return;
    const at = coordinates();
    drawn = await draw(
        canvas.value,
        tiles.value,
        at ? [{ name: place.value.name ?? '', lat: at[0], lng: at[1] }] : [],
        {
            lang: locale.value,
            onPick: (lat, lng) => set({ lat, lng }),
        },
    );
});

// Coordinates typed into the inputs move the pin too.
watch(
    () => [place.value.lat, place.value.lng],
    () => {
        const at = coordinates();
        if (at) drawn?.move(at[0], at[1]);
    },
);

onBeforeUnmount(() => drawn?.map.remove());
</script>

<template>
    <div class="flex flex-col gap-2">
        <div class="flex gap-2">
            <UInput
                v-model="query"
                icon="i-lucide-search"
                :placeholder="t('Find an address')"
                :aria-label="t('Find an address')"
                class="flex-1"
                :disabled
                @keydown.enter.prevent="search"
            />
            <UButton
                color="neutral"
                variant="outline"
                :label="t('Find')"
                :loading="searching"
                :disabled
                @click="search"
            />
        </div>
        <ul v-if="found" class="flex flex-col divide-y divide-default rounded-md border border-default text-sm">
            <li v-if="!found.length" class="px-3 py-2 text-muted">{{ t('No places found.') }}</li>
            <li v-for="hit in found" :key="`${hit.lat},${hit.lng}`">
                <button type="button" class="w-full px-3 py-2 text-left hover:bg-elevated" @click="choose(hit)">
                    <span class="block font-medium">{{ hit.name }}</span>
                    <span class="block text-muted">{{ hit.address }}</span>
                </button>
            </li>
        </ul>
        <div
            v-if="canDraw(tiles)"
            ref="canvas"
            class="h-72 overflow-hidden rounded-md border border-default"
            role="region"
            :aria-label="t('Map: click it or drag the pin to move the place')"
        />
        <p v-if="canDraw(tiles)" class="text-xs text-muted">
            {{ t('Click the map or drag the pin to move the place.') }}
        </p>
        <div class="grid gap-2 sm:grid-cols-2">
            <UInput
                :model-value="place.name ?? ''"
                :placeholder="t('Name of the place')"
                :aria-label="t('Name of the place')"
                maxlength="200"
                class="sm:col-span-2"
                :disabled
                @update:model-value="(next: string) => set({ name: next })"
            />
            <UInput
                :model-value="place.address ?? ''"
                :placeholder="t('Address')"
                :aria-label="t('Address')"
                maxlength="300"
                class="sm:col-span-2"
                :disabled
                @update:model-value="(next: string) => set({ address: next })"
            />
            <UInput
                :model-value="String(place.lat ?? '')"
                :placeholder="t('Latitude')"
                :aria-label="t('Latitude')"
                inputmode="decimal"
                :disabled
                @update:model-value="(next: string) => set({ lat: next })"
            />
            <UInput
                :model-value="String(place.lng ?? '')"
                :placeholder="t('Longitude')"
                :aria-label="t('Longitude')"
                inputmode="decimal"
                :disabled
                @update:model-value="(next: string) => set({ lng: next })"
            />
        </div>
        <div v-if="coordinates()">
            <UButton
                color="neutral"
                variant="ghost"
                size="sm"
                icon="i-lucide-x"
                :label="t('Remove the place')"
                :disabled
                @click="clear"
            />
        </div>
    </div>
</template>
