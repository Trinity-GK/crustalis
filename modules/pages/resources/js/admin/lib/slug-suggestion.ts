import { route } from '@/shared/routes';
import type { SlugSuggestion } from '@/shared/types';

export interface SlugSuggestions {
    /** Asks for a slug for `title`, at most every 250 ms. */
    suggest(title: string): void;
    /** Resolves once the slug for the last title is in: asks at once if a request is waiting. */
    settled(): Promise<void>;
}

/**
 * Suggests a slug for each title typed, from the server (`support/slugs.rs`), so the editor follows
 * the site's slug rules. Answers that arrive out of order are ignored. A fallback (for a title
 * without Latin letters) doesn't replace another fallback already in place, so it doesn't change on
 * every key. Saving and validating wait for `settled()`, so a title typed just before pressing save
 * still gets its slug.
 */
export function useSlugSuggestion(contentType: string, apply: (slug: string) => void): SlugSuggestions {
    let timer: ReturnType<typeof setTimeout> | undefined;
    let waiting: string | null = null;
    let inFlight: Promise<void> = Promise.resolve();
    let asked = 0;
    let showingFallback = false;

    async function ask(title: string, request: number): Promise<void> {
        if (title.trim() === '') {
            showingFallback = false;
            apply('');
            return;
        }

        const query = new URLSearchParams({ title, content_type: contentType });
        try {
            const response = await fetch(`${route('pages.admin.slug_suggestions.index')}?${query}`, {
                headers: { Accept: 'application/json' },
            });
            if (!response.ok || request !== asked) return;

            const suggestion = (await response.json()) as SlugSuggestion;
            if (suggestion.fallback && showingFallback) return;
            showingFallback = suggestion.fallback;
            apply(suggestion.slug);
        } catch {
            // Offline or interrupted: the slug stays as it is, and staff can type one.
        }
    }

    function send(): void {
        clearTimeout(timer);
        if (waiting === null) return;
        const title = waiting;
        waiting = null;
        inFlight = ask(title, asked);
    }

    return {
        suggest(title: string): void {
            clearTimeout(timer);
            asked++;
            waiting = title;
            timer = setTimeout(send, 250);
        },
        settled(): Promise<void> {
            send();
            return inFlight;
        },
    };
}
