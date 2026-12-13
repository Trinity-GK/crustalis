import type { AnyExtension } from '@tiptap/core';

// What a module's `resources/js/admin/EditingSession.vue` gives the page editor once the page is
// shared between several people (`PageHooks::editing_session` in Rust): extensions that bind the
// body's visual editor to the shared document, and what a save adds to say where it comes from.
// The component gets the page (`page`) and its hook's data (`data`), reads and writes the form
// through `editorForm`, and emits `ready` with this, `fallback` when the page has to use its lock,
// and `save` to save again (after a warning, say).
export interface SharedEditing {
    extensions: AnyExtension[];
    saveData(): Record<string, unknown>;
}
