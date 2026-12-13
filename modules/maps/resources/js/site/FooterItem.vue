<script setup lang="ts">
// Draws the map beside each `map` block's list of places (modules/maps/src/blocks.rs), when the
// block comes into view. For `type:` it fetches the type's items first and lists them too: they
// change without the page being rebuilt. When tiles come from a host that may set cookies, the map
// waits for the visitor to ask. Renders nothing itself.
import { router, usePage } from '@inertiajs/vue3';
import { nextTick, onBeforeUnmount, onMounted } from 'vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import { type Marker, type Tiles, canDraw, draw, host } from '../map';

const page = usePage();
const { t, locale } = useI18n();

function markersOf(block: HTMLElement): Marker[] {
    try {
        const parsed: unknown = JSON.parse(block.dataset.mapsPlaces ?? '[]');
        return Array.isArray(parsed) ? (parsed as Marker[]) : [];
    } catch {
        return [];
    }
}

function list(block: HTMLElement, markers: Marker[]): void {
    // Each block is filled once (data-maps-ready), after the places written in it.
    const list = block.querySelector('.maps-list');
    if (!list) return;
    for (const marker of markers) {
        const item = document.createElement('li');
        const name = document.createElement(marker.url ? 'a' : 'strong');
        name.textContent = marker.name;
        if (marker.url && name instanceof HTMLAnchorElement) name.href = marker.url;
        item.append(name);
        if (marker.address) {
            item.append(document.createElement('br'), document.createTextNode(marker.address));
        }
        list.append(item);
    }
}

async function fill(block: HTMLElement): Promise<void> {
    let markers = markersOf(block);
    const type = block.dataset.mapsType;
    if (type) {
        const response = await fetch(`${route('maps.places.index')}?${new URLSearchParams({ type })}`, {
            headers: { accept: 'application/json' },
        });
        if (response.ok) {
            const { places } = (await response.json()) as { places: Marker[] };
            list(block, places);
            markers = [...markers, ...places];
        }
    }
    const tiles = page.props.modules.maps as Tiles | undefined;
    if (!canDraw(tiles) || !markers.length) return;

    const canvas = document.createElement('div');
    canvas.className = 'maps-canvas';
    canvas.setAttribute('role', 'region');
    canvas.setAttribute('aria-label', t('Map'));
    const zoom = Number(block.dataset.mapsZoom) || undefined;
    const show = () => void draw(canvas, tiles, markers, { lang: locale.value, zoom });

    if (tiles.askFirst) {
        const ask = document.createElement('div');
        ask.className = 'maps-ask';
        const note = document.createElement('p');
        note.textContent = t('The map loads from :host, which may set cookies.', { host: host(tiles) });
        const button = document.createElement('button');
        button.type = 'button';
        button.className = 'underline underline-offset-4';
        button.textContent = t('Show the map');
        button.addEventListener('click', () => {
            ask.replaceWith(canvas);
            show();
        });
        ask.append(note, button);
        block.prepend(ask);
        return;
    }
    block.prepend(canvas);
    show();
}

const observer =
    typeof IntersectionObserver === 'undefined'
        ? undefined
        : new IntersectionObserver(
              (entries) => {
                  for (const entry of entries) {
                      if (!entry.isIntersecting) continue;
                      observer?.unobserve(entry.target);
                      void fill(entry.target as HTMLElement);
                  }
              },
              { rootMargin: '200px' },
          );

function apply(): void {
    for (const block of document.querySelectorAll<HTMLElement>('.maps-map:not([data-maps-ready])')) {
        block.dataset.mapsReady = '1';
        if (observer) observer.observe(block);
        else void fill(block);
    }
}

let stop: VoidFunction | undefined;

onMounted(() => {
    apply();
    stop = router.on('navigate', () => void nextTick(apply));
});

onBeforeUnmount(() => {
    stop?.();
    observer?.disconnect();
});
</script>

<template>
    <span hidden />
</template>
