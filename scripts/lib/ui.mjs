// The UI kits the public site can be built with (`npm run ui:set <kit>`). Each implements the same
// components under resources/js/site/ui/<kit>/ (Button, Card, Input, DropdownMenu, Sheet…), which
// pages import as `@/site/components/ui/<component>`, so pages and modules work with any of them.
// The admin always uses Nuxt UI.

import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

export const UI_LIST = 'cms.ui.json';

/** @type {Record<string, { label: string, description: string, packages: string[] }>} */
export const KITS = {
    shadcn: {
        label: 'shadcn-vue',
        description: 'Tailwind components on Reka UI, copied into the project (the default)',
        packages: [],
    },
    reka: {
        label: 'Reka UI',
        description: 'Unstyled, accessible primitives with plain styles to build your own look on',
        packages: [],
    },
    nuxtui: {
        label: 'Nuxt UI',
        description: "Nuxt UI's components, the same library as the admin",
        packages: [],
    },
    primevue: {
        label: 'PrimeVue',
        description: "PrimeVue's components with its Aura theme",
        packages: ['primevue@~4.5.5', '@primeuix/themes@~2.0.3', '@primeuix/styled@~0.7.4'],
    },
    vuetify: {
        label: 'Vuetify',
        description: "Vuetify's Material Design components",
        packages: ['vuetify'],
    },
    tailwind: {
        label: 'Tailwind',
        description: 'Plain HTML elements styled with Tailwind classes, no component library',
        packages: [],
    },
    none: {
        label: 'None',
        description: 'Bare, unstyled HTML elements, for a site that styles everything itself',
        packages: [],
    },
};

/** The kit the site is built with. */
export function currentKit(root) {
    const path = join(root, UI_LIST);
    const kit = existsSync(path) ? JSON.parse(readFileSync(path, 'utf8')).site : 'shadcn';
    if (!(kit in KITS)) {
        throw new Error(`${UI_LIST} names "${kit}", which isn't a UI kit: use ${Object.keys(KITS).join(', ')}`);
    }
    return kit;
}

/** Where a kit's components live, relative to the project. */
export function kitDir(kit) {
    return `resources/js/site/ui/${kit}`;
}
