// Other people in the body: their cursors and selections (y-tiptap's cursor plugin, fed by
// whispers rather than a sync server) and which block's form they have open (the pages module's
// block storage, `BlockNodeStorage`). Names come from the presence channel, by the user id the
// WebSocket server attaches to each whisper, never from what a whisper says.
import { Extension, type Editor } from '@tiptap/core';
import {
    absolutePositionToRelativePosition,
    relativePositionToAbsolutePosition,
    yCursorPlugin,
    ySyncPluginKey,
} from '@tiptap/y-tiptap';
import type { Awareness } from 'y-protocols/awareness';
import * as Y from 'yjs';
import type { BlockNodeStorage } from '@modules/pages/resources/js/admin/lib/block-node';

const COLORS = ['#2563eb', '#db2777', '#16a34a', '#ea580c', '#7c3aed', '#0891b2', '#ca8a04', '#dc2626'];

export function colorOf(userId: number): string {
    return COLORS[userId % COLORS.length]!;
}

export type CaretOptions = {
    awareness: Awareness;
    fragment: Y.XmlFragment;
    /** The user behind an awareness client, and their name; null when unknown. */
    personOf: (client: number) => { id: number; name: string } | null;
    /** Called once the editor exists. */
    onEditor: (editor: Editor) => void;
};

function caret(name: string, color: string): HTMLElement {
    const caret = document.createElement('span');
    caret.className = 'co-editing-caret';
    caret.style.borderColor = color;
    const label = document.createElement('span');
    label.className = 'co-editing-caret-name';
    label.style.backgroundColor = color;
    label.textContent = name;
    caret.append(label);
    return caret;
}

/** Where `editor`'s other people have a block form open, by block position. */
export function openBlocks(
    editor: Editor,
    awareness: Awareness,
    fragment: Y.XmlFragment,
    personOf: CaretOptions['personOf'],
): { pos: number; name: string }[] {
    const binding = ySyncPluginKey.getState(editor.state)?.binding;
    if (!binding) return [];
    const open: { pos: number; name: string }[] = [];
    awareness.getStates().forEach((state, client) => {
        if (client === awareness.clientID || !state.block) return;
        const person = personOf(client);
        if (!person) return;
        const position = Y.createRelativePositionFromJSON(state.block);
        const pos = relativePositionToAbsolutePosition(fragment.doc!, fragment, position, binding.mapping);
        if (pos !== null) open.push({ pos, name: person.name });
    });
    return open;
}

/** Tells the others which block's form this person has open, by a position that survives edits. */
export function markBlock(editor: Editor, awareness: Awareness, fragment: Y.XmlFragment, pos: number | null): void {
    const binding = ySyncPluginKey.getState(editor.state)?.binding;
    if (pos === null || !binding) {
        awareness.setLocalStateField('block', null);
        return;
    }
    const position = absolutePositionToRelativePosition(pos, fragment, binding.mapping);
    awareness.setLocalStateField('block', Y.relativePositionToJSON(position));
}

export function blockStorage(editor: Editor): BlockNodeStorage | undefined {
    return (editor.storage as unknown as Record<string, BlockNodeStorage | undefined>).cmsBlock;
}

export const Carets = Extension.create<CaretOptions>({
    name: 'coEditingCarets',

    addProseMirrorPlugins() {
        const { awareness, personOf } = this.options;
        return [
            yCursorPlugin(awareness, {
                // Only people the presence channel vouches for get a cursor.
                awarenessStateFilter: (current, client) => current !== client && personOf(client) !== null,
                cursorBuilder: (_user, client) => {
                    const person = personOf(client);
                    return caret(person?.name ?? '', colorOf(person?.id ?? 0));
                },
                selectionBuilder: (_user, client) => {
                    const person = personOf(client);
                    return { class: 'co-editing-selection', style: `background-color: ${colorOf(person?.id ?? 0)}33` };
                },
            }),
        ];
    },

    onCreate({ editor }) {
        this.options.onEditor(editor);
    },
});
