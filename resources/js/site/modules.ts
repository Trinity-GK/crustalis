// Account settings entries from installed modules. A module adds them in
// `modules/<name>/resources/js/site/settings-nav.ts`, which default-exports a `ModuleSettingsNav`.
import type { SharedProps } from '@/shared/types';

export interface ModuleSettingsEntry {
    label: string;
    href: string;
    /** Where it sits: see `settingsOrder` in `@/shared/settings-order` (default between two-factor and sessions). */
    order?: number;
}

/** Given the translator and the shared props, the entries to show (the server still checks access). */
export type ModuleSettingsNav = (context: { t: (text: string) => string; props: SharedProps }) => ModuleSettingsEntry[];
