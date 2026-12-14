// The frontend half of modules (src/modules/mod.rs is the Rust half). For each bundle, the virtual
// module `virtual:cms-modules/site` or `virtual:cms-modules/admin` exports the pages the installed
// modules add (loaded on demand, like core pages) and, for the admin, their sidebar entries from
// `modules/<name>/resources/js/admin/nav.ts`, their command palette entries from `…/admin/commands.ts`, and their overview cards from `…/admin/DashboardCard.vue`, editor panels from
// `…/admin/EditorPanel.vue` and items in the admin's top bar from `…/admin/HeaderItem.vue`; for the site, the sections they show under pages from
// `modules/<name>/resources/js/site/PageSection.vue` and items in its footer from `…/site/FooterItem.vue`; for both, how a
// content field kind is edited or shown from `…/<bundle>/fields/<kind>.vue` (the first module that has one wins); and each bundle's styles from `modules/<name>/resources/css/<bundle>.css`. Nothing of a module reaches a bundle it doesn't serve.
import { existsSync, readdirSync } from 'node:fs';
import { join, sep } from 'node:path';
import type { Plugin } from 'vite';
import { LIST, installed, pages } from '../../../scripts/lib/modules.mjs';

const PREFIX = 'virtual:cms-modules/';
const BUNDLES = ['site', 'admin'] as const;

export default function modules(): Plugin {
    const root = process.cwd();

    return {
        name: 'cms-modules',
        // `@modules/<name>/…` for a module's code that another module requires uses, and `@/admin/…`
        // for the admin panel's shell (layouts, components, helpers), which is the admin module's.
        config: () => ({
            resolve: {
                alias: [
                    { find: /^@modules\//, replacement: `${join(root, 'modules').split(sep).join('/')}/` },
                    {
                        find: /^@\/admin\//,
                        replacement: `${join(root, 'modules', 'admin', 'resources', 'js', 'admin').split(sep).join('/')}/`,
                    },
                ],
            },
        }),
        resolveId(id) {
            return id.startsWith(PREFIX) ? `\0${id}` : undefined;
        },
        load(id) {
            if (!id.startsWith(`\0${PREFIX}`)) {
                return undefined;
            }
            const bundle = id.slice(PREFIX.length + 1);
            if (!BUNDLES.includes(bundle as (typeof BUNDLES)[number])) {
                this.error(`Unknown module bundle "${bundle}": use site or admin.`);
            }

            const list = installed(root);
            const lines: string[] = [];
            const loaders: string[] = [];
            const navs: string[] = [];
            const commands: string[] = [];
            const sections: string[] = [];
            const cards: string[] = [];
            const panels: string[] = [];
            const sessions: string[] = [];
            const headerItems: string[] = [];
            const footerItems: string[] = [];
            const fields = new Map<string, string>();
            const settingsNavs: string[] = [];
            const loginOptions: string[] = [];

            for (const module of list) {
                for (const [component, file] of Object.entries(pages(root, module, bundle))) {
                    loaders.push(`    ${JSON.stringify(component)}: () => import(${JSON.stringify(`/${file}`)}),`);
                }
                const nav = join(module.dir, 'resources', 'js', bundle, 'nav.ts');
                if (bundle === 'admin' && existsSync(nav)) {
                    lines.push(`import nav_${module.name} from ${JSON.stringify(nav.replaceAll('\\', '/'))};`);
                    navs.push(`nav_${module.name}`);
                }
                const command = join(module.dir, 'resources', 'js', 'admin', 'commands.ts');
                if (bundle === 'admin' && existsSync(command)) {
                    lines.push(`import commands_${module.name} from ${JSON.stringify(command.replaceAll('\\', '/'))};`);
                    commands.push(`commands_${module.name}`);
                }
                const card = join(module.dir, 'resources', 'js', 'admin', 'DashboardCard.vue');
                if (bundle === 'admin' && existsSync(card)) {
                    const file = card.replaceAll('\\', '/');
                    cards.push(`    ${JSON.stringify(module.name)}: () => import(${JSON.stringify(file)}),`);
                }
                const panel = join(module.dir, 'resources', 'js', 'admin', 'EditorPanel.vue');
                if (bundle === 'admin' && existsSync(panel)) {
                    const file = panel.replaceAll('\\', '/');
                    panels.push(`    ${JSON.stringify(module.name)}: () => import(${JSON.stringify(file)}),`);
                }
                const session = join(module.dir, 'resources', 'js', 'admin', 'EditingSession.vue');
                if (bundle === 'admin' && existsSync(session)) {
                    const file = session.replaceAll('\\', '/');
                    sessions.push(`    ${JSON.stringify(module.name)}: () => import(${JSON.stringify(file)}),`);
                }
                const headerItem = join(module.dir, 'resources', 'js', 'admin', 'HeaderItem.vue');
                if (bundle === 'admin' && existsSync(headerItem)) {
                    const file = headerItem.replaceAll('\\', '/');
                    headerItems.push(`    ${JSON.stringify(module.name)}: () => import(${JSON.stringify(file)}),`);
                }
                const settingsNav = join(module.dir, 'resources', 'js', bundle, 'settings-nav.ts');
                if (existsSync(settingsNav)) {
                    lines.push(
                        `import settings_nav_${module.name} from ${JSON.stringify(settingsNav.replaceAll('\\', '/'))};`,
                    );
                    settingsNavs.push(`settings_nav_${module.name}`);
                }
                const styles = join(module.dir, 'resources', 'css', `${bundle}.css`);
                if (existsSync(styles)) {
                    lines.push(`import ${JSON.stringify(styles.replaceAll('\\', '/'))};`);
                }
                const footerItem = join(module.dir, 'resources', 'js', 'site', 'FooterItem.vue');
                if (bundle === 'site' && existsSync(footerItem)) {
                    const file = footerItem.replaceAll('\\', '/');
                    footerItems.push(`    ${JSON.stringify(module.name)}: () => import(${JSON.stringify(file)}),`);
                }
                const loginOption = join(module.dir, 'resources', 'js', bundle, 'LoginOption.vue');
                if (existsSync(loginOption)) {
                    const file = loginOption.replaceAll('\\', '/');
                    loginOptions.push(`    ${JSON.stringify(module.name)}: () => import(${JSON.stringify(file)}),`);
                }
                const fieldDir = join(module.dir, 'resources', 'js', bundle, 'fields');
                if (existsSync(fieldDir)) {
                    for (const file of readdirSync(fieldDir)
                        .filter((name) => name.endsWith('.vue'))
                        .sort()) {
                        const kind = file.slice(0, -'.vue'.length);
                        if (fields.has(kind)) continue;
                        const path = join(fieldDir, file).replaceAll('\\', '/');
                        fields.set(kind, `    ${JSON.stringify(kind)}: () => import(${JSON.stringify(path)}),`);
                    }
                }
                const section = join(module.dir, 'resources', 'js', 'site', 'PageSection.vue');
                if (bundle === 'site' && existsSync(section)) {
                    const file = section.replaceAll('\\', '/');
                    sections.push(`    ${JSON.stringify(module.name)}: () => import(${JSON.stringify(file)}),`);
                }
            }

            // The site's own sidebar entries, for its own staff pages (`make:page -- admin/…`), after
            // the modules'.
            const ownNav = join(root, 'resources', 'js', 'admin', 'nav.ts');
            if (bundle === 'admin' && existsSync(ownNav)) {
                lines.push(`import nav_site from ${JSON.stringify(ownNav.replaceAll('\\', '/'))};`);
                navs.push('nav_site');
            }

            lines.push(`export const pages = {\n${loaders.join('\n')}\n};`);
            lines.push(`export const loginOptions = {\n${loginOptions.join('\n')}\n};`);
            lines.push(`export const settingsNav = [${settingsNavs.join(', ')}];`);
            lines.push(`export const fields = {\n${[...fields.values()].join('\n')}\n};`);
            if (bundle === 'admin') {
                lines.push(`export const nav = [${navs.join(', ')}];`);
                lines.push(`export const commands = [${commands.join(', ')}];`);
                lines.push(`export const cards = {\n${cards.join('\n')}\n};`);
                lines.push(`export const panels = {\n${panels.join('\n')}\n};`);
                lines.push(`export const sessions = {\n${sessions.join('\n')}\n};`);
                lines.push(`export const headerItems = {\n${headerItems.join('\n')}\n};`);
            } else {
                lines.push(`export const sections = {\n${sections.join('\n')}\n};`);
                lines.push(`export const footerItems = {\n${footerItems.join('\n')}\n};`);
            }
            return lines.join('\n');
        },
        // Switching a module on or off changes the bundles: rebuild from the new list.
        configureServer(server) {
            server.watcher.add(join(root, LIST));
            server.watcher.on('change', (file) => {
                if (file === join(root, LIST)) {
                    void server.restart();
                }
            });
        },
    };
}
