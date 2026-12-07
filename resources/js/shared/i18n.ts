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
