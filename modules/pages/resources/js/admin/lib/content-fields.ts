import type { ContentField } from '@/shared/types';

/** A content field's value in the entry form: ids for files and items (see ContentFieldInput.vue),
 * and a list of entries for a group (ContentFieldGroup.vue). */
export type FieldValue = string | number | boolean | number[] | GroupEntry[] | Place | null;

/** A location field's value: coordinates, with a name and an address when it has them. */
export type Place = { lat?: number | string; lng?: number | string; name?: string; address?: string };

/** One entry of a group field: a value for each of the group's fields. */
export type GroupEntry = Record<string, FieldValue>;

/** What an unfilled field starts as in the form. */
export function emptyValue(field: ContentField): FieldValue {
    if (field.kind === 'toggle') return false;
    if (field.kind === 'media' || field.kind === 'reference') return field.many ? [] : null;
    if (field.kind === 'number') return null;
    if (field.kind === 'group') return [];
    if (field.kind === 'location') return null;
    return '';
}
