import { usePage } from '@inertiajs/vue3';
import { computed } from 'vue';

/**
 * Translations shared by the server (`resources/lang/{locale}.json`). Keys are the English text,
 * so a missing translation falls back to readable English. `:name` placeholders are replaced.
 */
export function useI18n() {
    const page = usePage();

    function t(key: string, params: Record<string, string | number> = {}): string {
        let text = page.props.messages?.[key] ?? key;

        for (const [name, value] of Object.entries(params)) {
            text = text.replaceAll(`:${name}`, String(value));
        }

        return text;
    }

    return { t, locale: computed(() => page.props.locale) };
}

export const LANGUAGE_NAMES: Record<string, string> = {
    en: 'English',
    ja: '日本語',
};

/**
 * A date (or date and time) in the page's language, identical on the server and in the browser.
 * Server-rendered pages are produced in Node, whose default language and time zone differ from the
 * visitor's; formatting with the default of either would show one text in the HTML and swap to
 * another when Vue takes over (a hydration mismatch). Times are shown in UTC for the same reason.
 */
export function formatDate(
    value: string | number | Date,
    locale: string,
    options: Intl.DateTimeFormatOptions = { dateStyle: 'medium' },
): string {
    return plainSpaces(new Intl.DateTimeFormat(locale, { timeZone: 'UTC', ...options }).format(new Date(value)));
}

/**
 * Formatted dates and times with ordinary spaces. Node puts thin and narrow no-break spaces into
 * times ("7:00 – 8:00 PM") where Chrome puts spaces, so text the server rendered wouldn't match
 * the browser's and the page would hydrate with a mismatch.
 */
export function plainSpaces(text: string): string {
    return text.replace(/[\u2009\u202F]/g, ' ');
}
