// Asks before leaving a form with unsaved edits: on links and back/forward inside the admin (an
// Inertia visit) and on closing or reloading the tab (the browser's own prompt). Inertia's useForm
// takes the saved values as its new starting point after a successful save, so leaving then doesn't ask.
// Actions that replace the page without a GET visit (restoring a revision, switching site) ask first
// with `confirmDiscardingChanges()`.
import { router } from '@inertiajs/vue3';
import { onBeforeUnmount } from 'vue';
import { useI18n } from '@/shared/i18n';

interface Guarded {
    isDirty: boolean;
}

/** The open forms' checks: every mounted `useUnsavedChanges` adds one. */
const guards = new Set<() => boolean>();

let ask: () => boolean = () => true;

/** True when nothing is unsaved, or the person agrees to lose it. */
export function confirmDiscardingChanges(): boolean {
    return ![...guards].some((dirty) => dirty()) || ask();
}

export function useUnsavedChanges(...forms: (Guarded | (() => boolean))[]): void {
    const { t } = useI18n();
    const dirty = () => forms.some((form) => (typeof form === 'function' ? form() : form.isDirty));
    ask = () => window.confirm(t('You have unsaved changes. Leave this page anyway?'));
    guards.add(dirty);

    const stopBefore = router.on('before', (event) => {
        const visit = event.detail.visit;
        // Saving, reloading parts of this page (live props) and prefetching aren't leaving.
        if (visit.method !== 'get' || visit.prefetch || visit.only.length > 0 || visit.except.length > 0) return;
        if (visit.url.pathname === window.location.pathname && visit.url.search === window.location.search) return;
        if (dirty() && !ask()) {
            event.preventDefault();
        }
    });

    function onUnload(event: BeforeUnloadEvent): void {
        if (dirty()) event.preventDefault();
    }
    window.addEventListener('beforeunload', onUnload);

    onBeforeUnmount(() => {
        guards.delete(dirty);
        stopBefore();
        window.removeEventListener('beforeunload', onUnload);
    });
}
