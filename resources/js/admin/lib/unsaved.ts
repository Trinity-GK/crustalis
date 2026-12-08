// Asks before leaving a form with unsaved edits: on links and back/forward inside the admin (an
// Inertia visit) and on closing or reloading the tab (the browser's own prompt). Inertia's useForm
// takes the saved values as its new starting point after a successful save, so leaving then doesn't ask.
import { router } from '@inertiajs/vue3';
import { onBeforeUnmount } from 'vue';
import { useI18n } from '@/shared/i18n';

interface Guarded {
    isDirty: boolean;
}

export function useUnsavedChanges(...forms: Guarded[]): void {
    const { t } = useI18n();
    const dirty = () => forms.some((form) => form.isDirty);

    const stopBefore = router.on('before', (event) => {
        const visit = event.detail.visit;
        // Saving, reloading parts of this page (live props) and prefetching aren't leaving.
        if (visit.method !== 'get' || visit.prefetch || visit.only.length > 0 || visit.except.length > 0) return;
        if (visit.url.pathname === window.location.pathname) return;
        if (dirty() && !window.confirm(t('You have unsaved changes. Leave this page anyway?'))) {
            event.preventDefault();
        }
    });

    function onUnload(event: BeforeUnloadEvent): void {
        if (dirty()) event.preventDefault();
    }
    window.addEventListener('beforeunload', onUnload);

    onBeforeUnmount(() => {
        stopBefore();
        window.removeEventListener('beforeunload', onUnload);
    });
}
