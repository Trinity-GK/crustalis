// Page lookup for both bundles: core pages from the bundle's own pages/ folder, then the pages
// installed modules add (resources/js/vite/modules.ts). Lazy either way, so each page is its own chunk.
type Loader = () => Promise<unknown>;

export function resolvePage(core: Record<string, Loader>, modules: Record<string, Loader>) {
    return async (name: string) => {
        const load = core[`./pages/${name}.vue`] ?? modules[name];
        if (!load) {
            throw new Error(`Page not found: ${name}`);
        }
        const module = (await load()) as { default?: unknown };
        // oxlint-disable-next-line typescript/no-explicit-any -- Inertia accepts any component here.
        return (module.default ?? module) as any;
    };
}
