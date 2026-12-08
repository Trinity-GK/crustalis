// Build-time icons, like @nuxt/icon: the code names icons as `set:name` strings (`lucide:house`,
// `cms:logo`), this plugin finds every such name in the source and bundles only those SVGs as the
// `virtual:cms-icons` module. Nothing is fetched at runtime, so the CSP stays 'self', and the
// site's server-rendered HTML already contains each SVG. `<Icon>` renders them.
//
// Sets: any installed `@iconify-json/<set>` package, plus `cms`: the SVG files in resources/icons.
// Names the code can't spell out (an icon chosen in content or settings) go in `safelist`.
// A name that doesn't exist fails the build.
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { getIconData, iconToSVG, parseSVGContent, convertParsedSVG } from '@iconify/utils';
import type { IconifyJSON } from '@iconify/types';
import type { Plugin, ViteDevServer } from 'vite';

interface Options {
    /** Iconify sets to look for, e.g. `['lucide']`. `cms` (resources/icons) is always included. */
    sets: string[];
    /** Folders whose files are scanned for icon names. */
    scan?: string[];
    /** Names used where the code can't spell them out. */
    safelist?: string[];
    /** Folder of custom SVGs, the `cms` set. */
    custom?: string;
}

export interface BundledIcon {
    body: string;
    viewBox: string;
}

const VIRTUAL = 'virtual:cms-icons';
const RESOLVED = `\0${VIRTUAL}`;
const SCANNED = /\.(vue|ts|tsx|js)$/;

export default function icons(options: Options): Plugin {
    const root = process.cwd();
    const scan = (options.scan ?? ['resources/js']).map((dir) => join(root, dir));
    const custom = join(root, options.custom ?? 'resources/icons');
    const sets = [...new Set(['cms', ...options.sets])];
    const pattern = new RegExp(`['"\`](?:${sets.join('|')}):[a-z0-9]+(?:-[a-z0-9]+)*['"\`]`, 'g');
    const collections = new Map<string, IconifyJSON>();
    let server: ViteDevServer | undefined;

    function collection(set: string): IconifyJSON {
        let icons = collections.get(set);
        if (!icons) {
            icons = set === 'cms' ? customSet(custom) : iconifySet(root, set);
            collections.set(set, icons);
        }
        return icons;
    }

    function usedNames(): string[] {
        const names = new Set(options.safelist ?? []);
        for (const file of scan.flatMap(files)) {
            if (
                file.includes(join('shared', 'generated')) ||
                file.includes(join('js', 'vite')) ||
                !SCANNED.test(file)
            ) {
                continue;
            }
            for (const match of readFileSync(file, 'utf8').matchAll(pattern)) {
                names.add(match[0].slice(1, -1));
            }
        }
        return [...names].sort();
    }

    return {
        name: 'cms-icons',
        configureServer(devServer) {
            server = devServer;
        },
        resolveId(id) {
            return id === VIRTUAL ? RESOLVED : undefined;
        },
        load(id) {
            if (id !== RESOLVED) {
                return undefined;
            }

            const bundled: Record<string, BundledIcon> = {};
            const missing: string[] = [];
            for (const name of usedNames()) {
                const [set, icon] = name.split(':');
                const data = getIconData(collection(set), icon);
                if (!data) {
                    missing.push(name);
                    continue;
                }
                const svg = iconToSVG(data);
                bundled[name] = {
                    body: svg.body,
                    viewBox: svg.viewBox.join(' '),
                };
            }

            if (missing.length) {
                const message = `Unknown icon(s): ${missing.join(', ')}. Check the name at https://icones.js.org or add an SVG to ${relative(root, custom)}.`;
                if (server) {
                    this.warn(message);
                } else {
                    this.error(message);
                }
            }

            return `export default ${JSON.stringify(bundled)};`;
        },
        // While developing, a newly named icon appears on save.
        handleHotUpdate({ file, server: devServer }) {
            if (SCANNED.test(file) || file.startsWith(custom)) {
                if (file.startsWith(custom)) {
                    collections.delete('cms');
                }
                const module = devServer.moduleGraph.getModuleById(RESOLVED);
                if (module) {
                    devServer.moduleGraph.invalidateModule(module);
                }
            }
        },
    };
}

function files(dir: string): string[] {
    if (!existsSync(dir)) {
        return [];
    }
    return readdirSync(dir).flatMap((entry) => {
        const path = join(dir, entry);
        return statSync(path).isDirectory() ? files(path) : [path];
    });
}

function iconifySet(root: string, set: string): IconifyJSON {
    const path = join(root, 'node_modules', '@iconify-json', set, 'icons.json');
    if (!existsSync(path)) {
        throw new Error(`Icon set "${set}" isn't installed: npm install -D @iconify-json/${set}`);
    }
    return JSON.parse(readFileSync(path, 'utf8')) as IconifyJSON;
}

function customSet(dir: string): IconifyJSON {
    const icons: IconifyJSON = { prefix: 'cms', icons: {} };
    for (const file of files(dir).filter((path) => path.endsWith('.svg'))) {
        const parsed = parseSVGContent(readFileSync(file, 'utf8'));
        const icon = parsed && convertParsedSVG(parsed);
        if (icon) {
            icons.icons[
                relative(dir, file)
                    .replace(/\.svg$/, '')
                    .replaceAll('\\', '/')
                    .replaceAll('/', '-')
            ] = icon;
        }
    }
    return icons;
}
