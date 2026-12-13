import { route } from '@/shared/routes';
import type { SlugSuggestion } from '@/shared/types';

/**
 * Suggests a slug for each title typed, from the server (`support/slugs.rs`), so the editor follows
 * the site's slug rules. Asks at most every 250 ms and ignores answers that arrive out of order. A
 * fallback (for a title without Latin letters) doesn't replace another fallback already in place,
 * so it doesn't change on every key.
 */
export function useSlugSuggestion(contentType: string, apply: (slug: string) => void): (title: string) => void {
    let timer: ReturnType<typeof setTimeout> | undefined;
    let asked = 0;
    let showingFallback = false;

    return (title: string): void => {
        clearTimeout(timer);
        const request = ++asked;
        timer = setTimeout(async () => {
            if (title.trim() === '') {
                showingFallback = false;
                apply('');
                return;
            }

            const query = new URLSearchParams({ title, content_type: contentType });
            const response = await fetch(`${route('pages.admin.slug_suggestions.index')}?${query}`, {
                headers: { Accept: 'application/json' },
            });
            if (!response.ok || request !== asked) return;

            const suggestion = (await response.json()) as SlugSuggestion;
            if (suggestion.fallback && showingFallback) return;
            showingFallback = suggestion.fallback;
            apply(suggestion.slug);
        }, 250);
    };
}
