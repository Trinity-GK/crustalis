import { usePage } from '@inertiajs/vue3';
import * as locales from '@nuxt/ui/locale';
import { computed } from 'vue';

/** Nuxt UI's own strings (pagination, empty tables, close buttons) in the admin's current language. */
export function useUiLocale() {
    const page = usePage();

    return computed(() => {
        const available = locales as Record<string, (typeof locales)['en']>;

        return available[page.props.locale] ?? locales.en;
    });
}
