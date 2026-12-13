// Account settings entries from installed modules, listed after two-factor. A module adds them in
// `modules/<name>/resources/js/site/settings-nav.ts`, which default-exports a `ModuleSettingsNav`.
import type { SharedProps } from '@/shared/types';

export interface ModuleSettingsEntry {
    label: string;
    href: string;
}

/** Given the translator and the shared props, the entries to show (the server still checks access). */
export type ModuleSettingsNav = (context: { t: (text: string) => string; props: SharedProps }) => ModuleSettingsEntry[];
