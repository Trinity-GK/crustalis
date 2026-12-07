import { onBeforeUnmount, onMounted, ref } from 'vue';

/**
 * Light, dark or follow the system, like Nuxt's color-mode module. The choice is remembered per
 * browser. A small script in the root view (resources/views/*.html, `THEME_SCRIPT` below) applies it
 * before the first paint so pages never flash the wrong theme; this composable keeps it in sync after.
 */
export type ThemePreference = 'system' | 'light' | 'dark';

const STORAGE_KEY = 'theme';

function stored(): ThemePreference {
    try {
        const value = window.localStorage.getItem(STORAGE_KEY);
        return value === 'light' || value === 'dark' ? value : 'system';
    } catch {
        return 'system';
    }
}

function apply(preference: ThemePreference): void {
    const dark =
        preference === 'dark' || (preference === 'system' && window.matchMedia('(prefers-color-scheme: dark)').matches);

    document.documentElement.classList.toggle('dark', dark);
    document.documentElement.style.colorScheme = dark ? 'dark' : 'light';
}

export function useTheme() {
    const preference = ref<ThemePreference>('system');
    let media: MediaQueryList | undefined;
    const followSystem = () => preference.value === 'system' && apply('system');

    onMounted(() => {
        preference.value = stored();
        media = window.matchMedia('(prefers-color-scheme: dark)');
        media.addEventListener('change', followSystem);
    });

    onBeforeUnmount(() => media?.removeEventListener('change', followSystem));

    function set(next: ThemePreference): void {
        preference.value = next;
        try {
            if (next === 'system') window.localStorage.removeItem(STORAGE_KEY);
            else window.localStorage.setItem(STORAGE_KEY, next);
        } catch {
            // Private windows may refuse storage; the theme still applies for this page view.
        }
        apply(next);
    }

    return { preference, set };
}
