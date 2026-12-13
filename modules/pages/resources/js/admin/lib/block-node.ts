// A page block (src/support/blocks.rs) in the visual editor: a fenced block such as ```hero, kept as
// its kind and its text, shown as a card and edited in a form. It reads and writes the same fence,
// so the page body stays the Markdown the site renders.
import { Node } from '@tiptap/core';
import { type NodeViewProps, VueNodeViewRenderer } from '@tiptap/vue-3';
import type { Component } from 'vue';
import BlockNodeView from '@modules/pages/resources/js/admin/components/BlockNodeView.vue';
import { fence } from '@modules/pages/resources/js/admin/lib/blocks';
import type { BlockType } from '@/shared/types';

export type BlockNodeOptions = { types: BlockType[] };

export const BlockNode = Node.create<BlockNodeOptions>({
    name: 'cmsBlock',
    group: 'block',
    atom: true,
    draggable: true,
    selectable: true,
    // Before the code block, which reads every other fence as code.
    priority: 1000,
    markdownTokenName: 'code',

    addOptions() {
        return { types: [] };
    },

    addAttributes() {
        return { kind: { default: '' }, source: { default: '' } };
    },

    parseHTML() {
        return [{ tag: 'div[data-cms-block]' }];
    },

    renderHTML({ node }) {
        return ['div', { 'data-cms-block': node.attrs.kind }];
    },

    parseMarkdown(token, helpers) {
        const kind = (token.lang ?? '').trim();
        const fenced = token.raw?.startsWith('```') || token.raw?.startsWith('~~~');
        if (!fenced || !this.options.types.some((type) => type.kind === kind)) return [];

        return helpers.createNode('cmsBlock', { kind, source: token.text ?? '' });
    },

    renderMarkdown(node) {
        return fence(node.attrs?.kind ?? '', node.attrs?.source ?? '');
    },

    addNodeView() {
        // The .vue shim types components loosely; the view takes TipTap's node view props.
        return VueNodeViewRenderer(BlockNodeView as unknown as Component<NodeViewProps>);
    },
});
