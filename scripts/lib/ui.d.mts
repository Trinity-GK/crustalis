export const UI_LIST: string;
export const KITS: Record<string, { label: string; description: string; packages: string[] }>;
export function currentKit(root: string): string;
export function kitDir(kit: string): string;
