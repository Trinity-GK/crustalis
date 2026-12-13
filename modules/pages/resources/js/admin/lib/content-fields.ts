import type { ContentField } from '@/shared/types';
import type { Day } from '@modules/pages/resources/js/places';

/** A content field's value in the entry form: ids for files and items (see ContentFieldInput.vue),
 * and a list of entries for a group (ContentFieldGroup.vue). */
export type FieldValue = string | number | boolean | number[] | GroupEntry[] | Place | Address | Money | Hours | null;

/** A location field's value: coordinates, with a name and an address when it has them. */
export type Place = { lat?: number | string; lng?: number | string; name?: string; address?: string };

/** An address field's value; coordinates when the maps module places it. */
export type Address = {
    street?: string;
    city?: string;
    region?: string;
    postal_code?: string;
    country?: string;
    lat?: number | string;
    lng?: number | string;
};

/** A money field's value: as stored, `amount` is in the currency's smallest unit (cents); the form
 * sends it as text in the main unit (`19.99`). */
export type Money = { amount?: number | string; currency?: string };

/** Times a place is open, each `[opens, closes]` as `HH:MM`. */
export type Span = [string, string];

/** An opening-hours field's value: the week, and exceptions by date (no times: closed). */
export type Hours = {
    week?: Partial<Record<Day, Span[]>>;
    exceptions?: Array<{ date: string; hours: Span[] }>;
};

/** One entry of a group field: a value for each of the group's fields. */
export type GroupEntry = Record<string, FieldValue>;

/** What an unfilled field starts as in the form. */
export function emptyValue(field: ContentField): FieldValue {
    if (field.kind === 'toggle') return false;
    if (field.kind === 'media' || field.kind === 'reference') return field.many ? [] : null;
    if (field.kind === 'number') return null;
    if (field.kind === 'group') return [];
    if (['location', 'money', 'address', 'hours'].includes(field.kind)) return null;
    return '';
}
