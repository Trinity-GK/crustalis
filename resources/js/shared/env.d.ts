/// <reference types="vite/client" />

declare module '*.vue' {
    import type { DefineComponent } from 'vue';
    const component: DefineComponent<object, object, unknown>;
    export default component;
}

declare module 'virtual:cms-modules/site' {
    export const pages: Record<string, () => Promise<unknown>>;
    export const sections: Record<string, () => Promise<{ default: import('vue').Component }>>;
    export const settingsNav: import('@/site/modules').ModuleSettingsNav[];
    export const footerItems: Record<string, () => Promise<{ default: import('vue').Component }>>;
    export const loginOptions: Record<string, () => Promise<{ default: import('vue').Component }>>;
    /** How a module shows a content field kind on the site, by kind (`fields/<kind>.vue`). */
    export const fields: Record<string, () => Promise<{ default: import('vue').Component }>>;
}

declare module 'virtual:cms-modules/admin' {
    export const pages: Record<string, () => Promise<unknown>>;
    export const nav: import('@/admin/modules').ModuleNav[];
    export const commands: import('@/admin/modules').ModuleCommands[];
    export const cards: Record<string, () => Promise<{ default: import('vue').Component }>>;
    export const panels: Record<string, () => Promise<{ default: import('vue').Component }>>;
    /** How a module shares the page editor between several people (`EditingSession.vue`). */
    export const sessions: Record<string, () => Promise<{ default: import('vue').Component }>>;
    export const headerItems: Record<string, () => Promise<{ default: import('vue').Component }>>;
    export const settingsNav: import('@/admin/modules').ModuleSettingsNav[];
    export const loginOptions: Record<string, () => Promise<{ default: import('vue').Component }>>;
    /** How a module edits a content field kind, by kind (`fields/<kind>.vue`). */
    export const fields: Record<string, () => Promise<{ default: import('vue').Component }>>;
}

declare module 'virtual:cms-icons' {
    const icons: Record<string, { body: string; viewBox: string }>;
    export default icons;
}
