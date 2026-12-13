<script setup lang="ts">
// The visual page body editor: Nuxt UI's TipTap editor reading and writing the same Markdown as the
// Markdown editor, with page blocks as cards edited in forms (lib/block-node.ts).
import type { AnyExtension, Editor } from '@tiptap/core';
import type { EditorToolbarItem } from '@nuxt/ui';
import { computed, ref, useTemplateRef, watch } from 'vue';
import { BlockNode } from '@modules/pages/resources/js/admin/lib/block-node';
import { useI18n } from '@/shared/i18n';
import type { BlockType } from '@/shared/types';

// `collaboration`: the extensions of a module that shares the editor between several people
// (`EditingSession.vue`). The document is theirs then, so the editor starts empty and its undo is
// theirs too.
const props = defineProps<{ types: BlockType[]; editable: boolean; lang?: string; collaboration?: AnyExtension[] }>();
const body = defineModel<string>({ required: true });
const emit = defineEmits<{ ready: [markdown: string]; blur: [] }>();

const { t } = useI18n();

const extensions = [BlockNode.configure({ types: props.types }), ...(props.collaboration ?? [])];
const starterKit = props.collaboration ? { undoRedo: false as const } : true;

// Nuxt UI exposes the TipTap editor once it exists; its `onCreate` can fire before this component
// is listening, so the editor is taken from there instead.
const root = useTemplateRef<{ editor?: Editor }>('root');
const editor = computed(() => root.value?.editor);

// The editor gets the body once and writes back only edits made after the body was checked
// (`editable`): reading Markdown in and writing it out again isn't always the same text, and a body
// the visual editor can't keep must never be replaced just by opening it here.
const initial = props.collaboration ? '' : body.value;
let written = body.value;

function changed(markdown: string): void {
    // A shared document changes under the editor too: the body follows it from the start.
    if (!props.editable && !props.collaboration) return;
    written = markdown;
    body.value = markdown;
}

watch(body, (markdown) => {
    // A shared document is the source of the body, never the other way round: setting it from the
    // form (after a save, say) would overwrite what the others typed meanwhile.
    if (props.collaboration) return;
    if (markdown !== written) {
        written = markdown;
        editor.value?.commands.setContent(markdown, { contentType: 'markdown', emitUpdate: false });
    }
});

watch(
    editor,
    (created) => {
        if (!created) return;
        // The editor reads `editable` only when it's made; it waits read-only until the body is checked.
        created.setEditable(props.editable, false);
        emit('ready', created.getMarkdown());
    },
    { immediate: true },
);

watch(
    () => props.editable,
    (editable) => editor.value?.setEditable(editable, false),
);

/** Puts Markdown (an image, a block's fence) in at the cursor, as the editor reads it. */
function insertMarkdown(markdown: string): void {
    editor.value?.chain().focus().insertContent(markdown, { contentType: 'markdown' }).run();
}

defineExpose({ insertMarkdown });

const link = ref('');
const linkOpen = ref(false);

function openLink(): void {
    link.value = editor.value?.getAttributes('link').href ?? '';
    linkOpen.value = true;
}

function setLink(): void {
    const chain = editor.value?.chain().focus().extendMarkRange('link');
    if (link.value.trim()) chain?.setLink({ href: link.value.trim() }).run();
    else chain?.unsetLink().run();
    linkOpen.value = false;
}

const toolbar = computed<EditorToolbarItem[][]>(() => [
    [
        {
            kind: 'heading',
            level: 2,
            icon: 'i-lucide-heading-2',
            tooltip: { text: t('Heading') },
            'aria-label': t('Heading'),
        },
        {
            kind: 'heading',
            level: 3,
            icon: 'i-lucide-heading-3',
            tooltip: { text: t('Subheading') },
            'aria-label': t('Subheading'),
        },
    ],
    [
        { kind: 'mark', mark: 'bold', icon: 'i-lucide-bold', tooltip: { text: t('Bold') }, 'aria-label': t('Bold') },
        {
            kind: 'mark',
            mark: 'italic',
            icon: 'i-lucide-italic',
            tooltip: { text: t('Italic') },
            'aria-label': t('Italic'),
        },
        { kind: 'mark', mark: 'code', icon: 'i-lucide-code', tooltip: { text: t('Code') }, 'aria-label': t('Code') },
    ],
    [
        {
            kind: 'bulletList',
            icon: 'i-lucide-list',
            tooltip: { text: t('Bulleted list') },
            'aria-label': t('Bulleted list'),
        },
        {
            kind: 'orderedList',
            icon: 'i-lucide-list-ordered',
            tooltip: { text: t('Numbered list') },
            'aria-label': t('Numbered list'),
        },
        {
            kind: 'blockquote',
            icon: 'i-lucide-text-quote',
            tooltip: { text: t('Quote') },
            'aria-label': t('Quote'),
        },
        {
            kind: 'codeBlock',
            icon: 'i-lucide-square-code',
            tooltip: { text: t('Code block') },
            'aria-label': t('Code block'),
        },
    ],
    [
        { kind: 'undo', icon: 'i-lucide-undo', tooltip: { text: t('Undo') }, 'aria-label': t('Undo') },
        { kind: 'redo', icon: 'i-lucide-redo', tooltip: { text: t('Redo') }, 'aria-label': t('Redo') },
    ],
]);
</script>

<template>
    <UEditor
        ref="root"
        v-slot="{ editor: current }"
        :model-value="initial"
        @update:model-value="changed"
        content-type="markdown"
        :extensions="extensions"
        :starter-kit="starterKit"
        :mention="false"
        :placeholder="t('Write, or add a block…')"
        :lang="lang"
        :aria-label="t('Body')"
        class="min-h-72 w-full rounded-md border border-default"
        :ui="{ base: 'min-h-64 px-4 py-3 sm:px-6', content: 'prose prose-zinc max-w-none dark:prose-invert' }"
        :on-blur="() => emit('blur')"
    >
        <div class="sticky top-0 z-10 flex flex-wrap items-center gap-1 border-b border-default bg-default px-2 py-1">
            <UEditorToolbar :editor="current" :items="toolbar" />
            <UPopover v-model:open="linkOpen">
                <UButton
                    icon="i-lucide-link"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    :aria-label="t('Link')"
                    :class="current.isActive('link') ? 'text-primary' : ''"
                    @click="openLink"
                />
                <template #content>
                    <form class="flex gap-2 p-2" @submit.prevent="setLink">
                        <UInput
                            v-model="link"
                            placeholder="https://… or /page"
                            :aria-label="t('Link address')"
                            autofocus
                        />
                        <UButton type="submit" :label="t('Apply')" size="sm" />
                    </form>
                </template>
            </UPopover>
            <slot name="toolbar" />
        </div>
    </UEditor>
</template>
