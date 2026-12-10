import type { ContentField } from '@/shared/types';

/** A content field's value in the entry form: ids for files and items (see ContentFieldInput.vue). */
export type FieldValue = string | number | boolean | number[] | null;

/** What an unfilled field starts as in the form. */
export function emptyValue(field: ContentField): FieldValue {
    if (field.kind === 'toggle') return false;
    if (field.kind === 'media' || field.kind === 'reference') return field.many ? [] : null;
    if (field.kind === 'number') return null;
    return '';
}
