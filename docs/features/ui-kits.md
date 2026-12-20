# UI kits

The public site can be built with one of seven UI kits. `npm run setup` asks which one, and you can switch later:

```sh
npm run ui:list              # the kits, the current one starred
npm run ui:set primevue      # switch, then rebuild (npm run build:ssr) or restart npm run dev
```

| Kit | `ui:set` name | What the site gets |
| --- | --- | --- |
| shadcn-vue | `shadcn` | Tailwind components on Reka UI, copied into the project (the default) |
| Reka UI | `reka` | Reka's unstyled, accessible primitives with plain CSS classes to restyle ([kit.css](../../resources/js/site/ui/reka/kit.css)) |
| Nuxt UI | `nuxtui` | Nuxt UI's components, the library the admin uses |
| PrimeVue | `primevue` | PrimeVue 4's components with its Aura theme |
| Vuetify | `vuetify` | Vuetify's Material Design components |
| Tailwind | `tailwind` | Plain HTML elements styled with Tailwind classes, no component library |
| None | `none` | Bare, unstyled HTML elements, for a site that styles everything itself |

The admin always uses Nuxt UI; this choice is only for the site. Every kit draws its colours from the site's palette (the tokens in [site.css](../../resources/css/site.css)), and light and dark mode work with all of them.

## How it works

Each kit is a folder, `resources/js/site/ui/<kit>/`, with the same components: `alert`, `avatar`, `badge`, `button`, `card`, `checkbox`, `dropdown-menu`, `input`, `label`, `separator` and `sheet`, with the same props (`variant`, `size`, `as-child`, `v-model`…). Pages, layouts and modules import them as `@/site/components/ui/<component>`, which the build points at the kit in `cms.ui.json` ([resources/js/vite/ui-kit.ts](../../resources/js/vite/ui-kit.ts)). So pages never name a kit, and switching changes the look without touching them.

A kit's `setup.ts` installs its library into the Vue app (for the browser and for server rendering), and its `kit.css` holds its global styles. The menus and the mobile menu use Reka UI underneath in every kit except Tailwind and None, which use a small menu of their own and a native `<dialog>`.

`ui:set` installs the kit's packages if they're missing, writes `cms.ui.json`, and points the type checker at the kit (`tsconfig.json`). Only the chosen kit is built, linted and type-checked; local CI's `ui-kits` job (in `npm run ci -- --full`, and whenever a kit changes) checks the others.

## Security and server rendering

The site's content security policy allows only styles it serves or signs. Nuxt UI, PrimeVue and Vuetify add inline styles while pages run, so with those kits the server allows inline styles on the site, as it does for the admin ([src/support/ui_kit.rs](../../src/support/ui_kit.rs)). The server reads `cms.ui.json` when it's compiled, so rebuild it after switching too (`npm run dev` does).

Every kit renders on the server. PrimeVue's theme is built into the stylesheet at build time, so pages are styled before any script runs.

The PrimeVue kit stays on PrimeVue 4, which is MIT. PrimeVue 5 and the PrimeUI packages released with it need a license key, are free only for small organisations, and can't be redistributed as part of a development tool, so Crustalis doesn't move to them.

## Adding components

The shared components are a starting point. Add more to your kit's folder and import them the same way; a component only one kit has works only with that kit. With shadcn-vue, `npm run shadcn -- add <component>` copies one in.

PrimeVue is pinned to the 4.x line, which is MIT-licensed; PrimeVue 5 needs a PrimeUI licence key.
