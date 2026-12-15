// An event's dates as text, in the event's own time zone rather than the reader's: the server
// renders the same text the browser would, and "19:00 in Amsterdam" means what the organiser wrote.

import { plainSpaces } from '@/shared/i18n';

export type Span = { starts: string; ends: string };

const DATE: Intl.DateTimeFormatOptions = { weekday: 'short', day: 'numeric', month: 'short', year: 'numeric' };

/** "Mon, 4 Jan 2027, 19:00 – 21:00", or for an all-day event its day or days. */
export function when(span: Span, allDay: boolean, timeZone: string, locale: string): string {
    const starts = new Date(span.starts);
    if (allDay) {
        // An all-day event ends at the midnight after its last day.
        const last = new Date(new Date(span.ends).getTime() - 1);
        return plainSpaces(new Intl.DateTimeFormat(locale, { ...DATE, timeZone }).formatRange(starts, last));
    }
    const format = new Intl.DateTimeFormat(locale, { ...DATE, hour: 'numeric', minute: '2-digit', timeZone });
    return plainSpaces(format.formatRange(starts, new Date(span.ends)));
}

/** The time of day it starts, for a calendar grid. */
export function startTime(starts: string, timeZone: string, locale: string): string {
    return plainSpaces(new Intl.DateTimeFormat(locale, { timeStyle: 'short', timeZone }).format(new Date(starts)));
}

/** The day of the month and the month's short name, for a date badge. */
export function badge(starts: string, timeZone: string, locale: string): { day: string; month: string } {
    const date = new Date(starts);
    return {
        day: new Intl.DateTimeFormat(locale, { day: 'numeric', timeZone }).format(date),
        month: new Intl.DateTimeFormat(locale, { month: 'short', timeZone }).format(date),
    };
}

/** A calendar day (`YYYY-MM-DD`) as text, read as the day it is everywhere. */
export function day(date: string, locale: string, options: Intl.DateTimeFormatOptions): string {
    return plainSpaces(
        new Intl.DateTimeFormat(locale, { timeZone: 'UTC', ...options }).format(new Date(`${date}T00:00:00Z`)),
    );
}
