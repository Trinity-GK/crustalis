// Draws a map for the site and the admin with MapLibre GL, from where the maps module's settings
// say tiles come from (`modules.maps`, modules/maps/src/tiles.rs). Loaded only when a page has a
// map. MapLibre runs its worker from a file on the site, which the content security policy allows.
import type { MapMouseEvent, Map as MapLibreMap, StyleSpecification } from 'maplibre-gl';

export type Tiles = {
    source: 'openfreemap' | 'self_hosted' | 'custom';
    style: string | null;
    file: string | null;
    glyphs: string | null;
    askFirst: boolean;
    attribution: string;
};

export type Marker = { name: string; address?: string | null; lat: number; lng: number; url?: string | null };

type MapLibre = typeof import('maplibre-gl');

let loading: Promise<MapLibre> | undefined;

function maplibre(): Promise<MapLibre> {
    loading ??= (async () => {
        const [library, worker] = await Promise.all([
            import('maplibre-gl'),
            import('maplibre-gl/dist/maplibre-gl-worker.mjs?worker&url'),
        ]);
        library.setWorkerUrl(worker.default);
        return library;
    })();
    return loading;
}

let pmtilesReady = false;

/** Whether this site can draw maps at all: a map file must be set when tiles come from one. */
export function canDraw(tiles: Tiles | undefined): tiles is Tiles {
    return Boolean(tiles && (tiles.source === 'self_hosted' ? tiles.file : tiles.style));
}

/** The host a map's tiles come from, for the "ask first" notice. */
export function host(tiles: Tiles): string {
    try {
        return new URL(tiles.style ?? tiles.file ?? '', window.location.href).host;
    } catch {
        return '';
    }
}

async function style(maplibregl: MapLibre, tiles: Tiles, lang: string): Promise<string | StyleSpecification> {
    if (tiles.source !== 'self_hosted') return tiles.style ?? '';
    const [{ Protocol }, basemaps] = await Promise.all([import('pmtiles'), import('@protomaps/basemaps')]);
    if (!pmtilesReady) {
        maplibregl.addProtocol('pmtiles', new Protocol().tile);
        pmtilesReady = true;
    }
    const flavor = document.documentElement.classList.contains('dark') ? 'dark' : 'light';
    // Labels need fonts and icons need a sprite, and both would come from elsewhere: without a
    // fonts address the map has none, so nothing leaves the site.
    const layers = basemaps
        .layers('protomaps', basemaps.namedFlavor(flavor), { lang })
        .filter((layer) => layer.type !== 'symbol' || (tiles.glyphs && !('icon-image' in (layer.layout ?? {}))));
    const file = new URL(tiles.file ?? '', window.location.href).href;
    return {
        version: 8,
        ...(tiles.glyphs ? { glyphs: tiles.glyphs } : {}),
        sources: { protomaps: { type: 'vector', url: `pmtiles://${file}`, attribution: tiles.attribution } },
        layers,
    };
}

/** What a marker's popup says: its name (a link to its page when it has one) and its address. */
function popup(marker: Marker): HTMLElement {
    const box = document.createElement('div');
    const name = document.createElement(marker.url ? 'a' : 'strong');
    name.textContent = marker.name;
    if (marker.url && name instanceof HTMLAnchorElement) name.href = marker.url;
    box.append(name);
    if (marker.address) {
        const address = document.createElement('div');
        address.textContent = marker.address;
        box.append(address);
    }
    return box;
}

export type Drawn = { map: MapLibreMap; move: (lat: number, lng: number) => void };

/** Draws `markers` in `container`. With `onPick`, the map is a picker: one draggable pin, moved
 * by clicking, that reports where it went. */
export async function draw(
    container: HTMLElement,
    tiles: Tiles,
    markers: Marker[],
    options: { lang: string; zoom?: number; onPick?: (lat: number, lng: number) => void },
): Promise<Drawn> {
    const maplibregl = await maplibre();
    const map = new maplibregl.Map({
        container,
        style: await style(maplibregl, tiles, options.lang),
        center: markers.length ? [markers[0].lng, markers[0].lat] : [0, 20],
        zoom: markers.length ? (options.zoom ?? 14) : 1,
        cooperativeGestures: !options.onPick,
        attributionControl: { compact: true },
    });
    map.addControl(new maplibregl.NavigationControl({ showCompass: false }));
    // MapLibre 6 can size its canvas before a narrow layout settles, leaving a strip on phones.
    map.once('load', () => map.resize());

    const pins = markers.map((marker) => {
        const pin = new maplibregl.Marker({ draggable: Boolean(options.onPick) })
            .setLngLat([marker.lng, marker.lat])
            .addTo(map);
        pin.getElement().setAttribute('aria-label', marker.name);
        if (!options.onPick) pin.setPopup(new maplibregl.Popup({ offset: 24 }).setDOMContent(popup(marker)));
        return pin;
    });

    if (markers.length > 1) {
        const bounds = new maplibregl.LngLatBounds();
        markers.forEach((marker) => bounds.extend([marker.lng, marker.lat]));
        map.fitBounds(bounds, { padding: 48, maxZoom: options.zoom ?? 15, animate: false });
    }

    let pin = pins[0];
    const move = (lat: number, lng: number) => {
        if (!pin) {
            pin = new maplibregl.Marker({ draggable: true }).setLngLat([lng, lat]).addTo(map);
            pin.on('dragend', () => report());
        }
        pin.setLngLat([lng, lat]);
        map.easeTo({ center: [lng, lat], zoom: Math.max(map.getZoom(), 14) });
    };
    const report = () => {
        const at = pin?.getLngLat();
        if (at && options.onPick) options.onPick(Number(at.lat.toFixed(6)), Number(at.lng.toFixed(6)));
    };
    if (options.onPick) {
        pin?.on('dragend', () => report());
        map.on('click', (event: MapMouseEvent) => {
            move(event.lngLat.lat, event.lngLat.lng);
            report();
        });
    }

    return { map, move };
}
