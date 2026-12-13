// MapLibre's build for strict content security policies, which loads its worker from a file on the
// site instead of a blob: the same API as the main build, as one object (a UMD bundle).
declare module 'maplibre-gl/dist/maplibre-gl-csp.js' {
    const maplibregl: typeof import('maplibre-gl');
    export default maplibregl;
}
