export interface Manifest {
    name: string;
    description: string;
    version: string;
    cms: string;
    bundles: string[];
    env?: Record<string, { default: string; description: string }>;
    tables?: string[];
    requires?: string[];
    conflicts?: string[];
    guide?: { title: string; path: string };
}

export interface InstalledModule {
    name: string;
    dir: string;
    manifest: Manifest;
}

export const LIST: string;
export function cmsVersion(root: string): string;
export function listed(root: string): string[];
export function available(root: string): string[];
export function manifest(root: string, name: string): Manifest;
export function installed(root: string): InstalledModule[];
export function compatible(range: string, version: string): boolean;
export function pages(root: string, module: InstalledModule, bundle: string): Record<string, string>;
export function files(dir: string): string[];
