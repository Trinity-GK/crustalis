import type { FieldDefinition } from '@/shared/types';

/** A field definition as the content model form edits it: every kind's settings at once, so
 * switching kinds keeps what was typed, and options as text, one per line. */
export type EditableField = {
    key: string;
    label: string;
    required: boolean;
    kind: string;
    max: number;
    min: number;
    many: boolean;
    types: string[];
    optionsText: string;
    fields: EditableField[];
};

export const FIELD_KINDS = [
    'text',
    'long_text',
    'markdown',
    'number',
    'toggle',
    'date',
    'date_time',
    'choice',
    'media',
    'reference',
    'link',
    'colour',
    'location',
    'phone',
    'money',
    'address',
    'hours',
    'group',
] as const;

/** Each kind's usual limit, for a field that's just been switched to it. */
const DEFAULT_MAX: Record<string, number> = {
    text: 255,
    long_text: 5000,
    markdown: 20000,
    number: 1000,
    group: 10,
};

export function blankField(): EditableField {
    return {
        key: '',
        label: '',
        required: false,
        kind: 'text',
        max: 255,
        min: 0,
        many: false,
        types: [],
        optionsText: '',
        fields: [],
    };
}

/** The usual limit when the kind changes, unless one was typed for this kind. */
export function switchKind(field: EditableField, kind: string): EditableField {
    return { ...field, kind, max: DEFAULT_MAX[kind] ?? field.max };
}

export function editable(field: FieldDefinition): EditableField {
    const any = field as FieldDefinition & Record<string, unknown>;
    return {
        ...blankField(),
        key: field.key,
        label: field.label,
        required: field.required,
        kind: field.kind,
        max: typeof any.max === 'number' ? any.max : (DEFAULT_MAX[field.kind] ?? 255),
        min: typeof any.min === 'number' ? any.min : 0,
        many: any.many === true,
        types: Array.isArray(any.types) ? (any.types as string[]) : [],
        optionsText: Array.isArray(any.options)
            ? (any.options as Array<[string, string]>).map(([value, label]) => `${value}: ${label}`).join('\n')
            : '',
        fields: Array.isArray(any.fields) ? (any.fields as FieldDefinition[]).map(editable) : [],
    };
}

/** `value: Label` per line; a line without a value gets one made from its label. */
export function parseOptions(text: string): Array<[string, string]> {
    return text
        .split('\n')
        .map((line) => line.trim())
        .filter(Boolean)
        .map((line) => {
            const colon = line.indexOf(':');
            if (colon > 0) return [line.slice(0, colon).trim(), line.slice(colon + 1).trim()];
            return [slug(line), line];
        });
}

/** Lowercase letters, digits and underscores, starting with a letter: a field or type key. */
export function keyFrom(text: string): string {
    return slug(text)
        .replace(/-/g, '_')
        .replace(/^[^a-z]+/, '')
        .slice(0, 40);
}

export function slug(text: string): string {
    return text
        .normalize('NFKD')
        .replace(/[̀-ͯ]/g, '')
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-+|-+$/g, '')
        .slice(0, 40);
}

/** What the server stores for a field: only its kind's settings. */
export function definition(field: EditableField): Record<string, unknown> {
    const base = { key: field.key, label: field.label, required: field.required, kind: field.kind };
    switch (field.kind) {
        case 'text':
        case 'long_text':
        case 'markdown':
            return { ...base, max: field.max };
        case 'number':
            return { ...base, min: field.min, max: field.max };
        case 'choice':
            return { ...base, options: parseOptions(field.optionsText) };
        case 'media':
            return { ...base, many: field.many };
        case 'reference':
            return { ...base, types: field.types, many: field.many };
        case 'group':
            return { ...base, max: field.max, fields: field.fields.map(definition) };
        default:
            return base;
    }
}
