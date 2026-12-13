import type { InjectionKey } from 'vue';

// The page and entry editors provide their form under this key, so a module's editor panel
// (`resources/js/admin/EditorPanel.vue`) can fill a field the way typing would: the change is saved
// with the page, through the usual approvals, locks and revisions.
export interface EditorForm {
    title: string;
    excerpt: string;
    body: string;
    seo_title: string;
    seo_description: string;
}

export const editorForm: InjectionKey<EditorForm> = Symbol('editorForm');
