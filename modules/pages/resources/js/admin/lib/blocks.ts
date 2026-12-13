// Reading and writing a block's text for its form: `key: value` lines (src/support/blocks.rs's
// `Fields`), or the gallery's `address | caption` lines.
import { route } from '@/shared/routes';
import type { BlockType } from '@/shared/types';

let types: Promise<BlockType[]> | null = null;

/** The blocks this site offers (`pages.admin.block_types.index`), asked for once per visit. */
export function blockTypes(): Promise<BlockType[]> {
    types ??= fetch(route('pages.admin.block_types.index'), { headers: { Accept: 'application/json' } }).then(
        (response) => (response.ok ? (response.json() as Promise<BlockType[]>) : []),
    );
    return types;
}

/** Set when a block is added from the menu, so its card opens the form once it appears. */
export const opening = { next: false };

/** The fence for a block: its kind, then its text. */
export function fence(kind: string, source: string): string {
    return ['```' + kind, source.replace(/\n+$/, ''), '```'].join('\n');
}

/** The `key: value` lines, by key. Lines that aren't one are kept under their position. */
export function readFields(source: string): Record<string, string> {
    const values: Record<string, string> = {};
    for (const line of source.split('\n')) {
        const at = line.indexOf(':');
        if (at > 0) values[line.slice(0, at).trim()] = line.slice(at + 1).trim();
    }
    return values;
}

/**
 * The text for a form's values: its own fields in order, then keys the form doesn't know (a newer
 * module's, or typed by hand) as they were, so editing never loses them. Empty values are left out.
 */
export function writeFields(type: BlockType, values: Record<string, string>): string {
    const known = type.fields.map((field) => field.key);
    const keys = [...known, ...Object.keys(values).filter((key) => !known.includes(key))];

    return keys
        .map((key) => [key, oneLine(values[key] ?? '')] as const)
        .filter(([, value]) => value !== '')
        .map(([key, value]) => `${key}: ${value}`)
        .join('\n');
}

export type GalleryImage = { src: string; caption: string };

export function readImages(source: string): GalleryImage[] {
    return source
        .split('\n')
        .map((line) => line.trim())
        .filter((line) => line !== '')
        .map((line) => {
            const at = line.indexOf('|');
            return at < 0
                ? { src: line, caption: '' }
                : { src: line.slice(0, at).trim(), caption: line.slice(at + 1).trim() };
        });
}

export function writeImages(images: GalleryImage[]): string {
    return images
        .filter((image) => image.src.trim() !== '')
        .map((image) => {
            const caption = oneLine(image.caption);
            return caption ? `${image.src.trim()} | ${caption}` : image.src.trim();
        })
        .join('\n');
}

/** A button's `Label | /address`, split for its two inputs. */
export function readButton(value: string): { label: string; href: string } {
    const at = value.indexOf('|');
    return at < 0
        ? { label: value.trim(), href: '' }
        : { label: value.slice(0, at).trim(), href: value.slice(at + 1).trim() };
}

export function writeButton(label: string, href: string): string {
    const name = oneLine(label).replace(/\|/g, '');
    return name || href.trim() ? `${name} | ${href.trim()}` : '';
}

/** What a new block of this type starts with: its keys to fill in, or its example. */
export function starter(type: BlockType): string {
    if (type.fields.length > 0) return type.fields.map((field) => `${field.key}: `).join('\n');
    return type.images ? '' : type.example;
}

/** Whether a block's text has nothing filled in yet. */
export function isBlank(source: string): boolean {
    return source.replace(/^[\w-]+:\s*$/gm, '').trim() === '';
}

function oneLine(text: string): string {
    return text.replace(/\s*\n\s*/g, ' ').trim();
}
