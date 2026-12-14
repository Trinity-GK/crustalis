<script setup lang="ts">
// The page body editor: a visual editor (BlockEditor) or the Markdown itself, with a live preview
// rendered by the server (exactly as the site renders it) and an image picker for the media
// library. Both editors write the same Markdown; each person's choice is remembered.
import { useHttp } from '@inertiajs/vue3';
import { useLocalStorage } from '@vueuse/core';
import { computed, onMounted, ref, useTemplateRef } from 'vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import BlockEditor from '@modules/pages/resources/js/admin/components/BlockEditor.vue';
import MediaPicker from './MediaPicker.vue';
import { blockTypes, fence, opening, starter } from '@modules/pages/resources/js/admin/lib/blocks';
import { mediaMarkdown } from '@modules/media/resources/js/admin/lib/media';
import type { BlockType, MarkdownPreview, MediaItem } from '@/shared/types';

import type { AnyExtension } from '@tiptap/core';

// `collaboration`: a shared editor's extensions (BlockEditor). The body is the shared document's
// then: it was checked when the document started, and the Markdown can't be edited apart from it.
const props = defineProps<{ rows?: number; lang?: string; collaboration?: AnyExtension[] }>();
const body = defineModel<string>({ required: true });
const emit = defineEmits<{ blur: [] }>();

const { t } = useI18n();

const editor = useLocalStorage<'visual' | 'markdown'>('cms.body-editor', 'visual');
const mode = ref<'visual' | 'write' | 'preview'>(editor.value === 'visual' || props.collaboration ? 'visual' : 'write');
const previewHtml = ref('');
const preview = useHttp<{ body: string }, MarkdownPreview>('post', route('pages.admin.markdown_previews.store'), {
    body: '',
});

async function render(markdown: string): Promise<string> {
    preview.body = markdown;
    return (await preview.submit()).html;
}

async function showPreview(): Promise<void> {
    mode.value = 'preview';
    previewHtml.value = await render(body.value);
}

function show(next: 'visual' | 'write'): void {
    mode.value = next;
    if (props.collaboration) return;
    editor.value = next === 'visual' ? 'visual' : 'markdown';
    if (next === 'visual') checked.value = false;
}

const types = ref<BlockType[] | null>(null);
onMounted(async () => {
    types.value = await blockTypes();
});

// The visual editor writes Markdown its own way (`-` for lists, `*` for emphasis…). It only takes
// over a body when the site renders what it would write exactly as it renders the body now;
// otherwise (a table, raw HTML) the body stays in the Markdown editor, unchanged.
const checked = ref(false);
const kept = ref(true);

async function check(markdown: string): Promise<void> {
    if (props.collaboration || markdown.trim() === body.value.trim()) {
        kept.value = true;
    } else {
        try {
            // One after the other: both go through the same request form.
            const before = await render(body.value);
            kept.value = same(before, await render(markdown));
        } catch {
            kept.value = false;
        }
    }
    checked.value = true;
    if (!kept.value) {
        mode.value = 'write';
    }
}

function same(a: string, b: string): boolean {
    const squeeze = (html: string) => html.replace(/>\s+</g, '><').replace(/\s+/g, ' ').trim();
    return squeeze(a) === squeeze(b);
}

const blockEditor = useTemplateRef<InstanceType<typeof BlockEditor>>('visual');

const pickerOpen = ref(false);

function openPicker(): void {
    pickerOpen.value = true;
}

const textarea = useTemplateRef<{ textareaRef?: HTMLTextAreaElement }>('textarea');

/** Inserts the image's (or the document link's) Markdown at the cursor (or at the end) and returns to writing. */
function insert(item: MediaItem): void {
    insertText(mediaMarkdown(item));
}

// Page blocks (src/support/blocks.rs): fenced blocks the server renders, such as a hero, a call to
// action or a gallery, and those modules and plugins add.
const blocks = computed(() => [
    (types.value ?? []).map((type) => ({
        label: t(type.label),
        icon: type.icon,
        onSelect: () => insertText(fence(type.kind, starter(type))),
    })),
]);

function insertText(markdown: string): void {
    if (mode.value === 'visual' && blockEditor.value) {
        opening.next = markdown.startsWith('```');
        blockEditor.value.insertMarkdown(markdown);
        return;
    }

    const element = textarea.value?.textareaRef;
    const at = element ? element.selectionStart : body.value.length;
    const before = body.value.slice(0, at);
    const after = body.value.slice(at);
    const spacer = before && !before.endsWith('\n\n') ? (before.endsWith('\n') ? '\n' : '\n\n') : '';

    body.value = `${before}${spacer}${markdown}\n\n${after}`;
    mode.value = 'write';
}
</script>

<template>
    <div class="space-y-2">
        <div class="flex items-center gap-1">
            <UButton
                :label="t('Visual')"
                size="xs"
                :color="mode === 'visual' ? 'primary' : 'neutral'"
                :variant="mode === 'visual' ? 'soft' : 'ghost'"
                @click="show('visual')"
            />
            <UButton
                :label="t('Markdown')"
                size="xs"
                :color="mode === 'write' ? 'primary' : 'neutral'"
                :variant="mode === 'write' ? 'soft' : 'ghost'"
                @click="show('write')"
            />
            <UButton
                :label="t('Preview')"
                size="xs"
                :color="mode === 'preview' ? 'primary' : 'neutral'"
                :variant="mode === 'preview' ? 'soft' : 'ghost'"
                :loading="preview.processing && mode === 'preview'"
                @click="showPreview"
            />
            <UDropdownMenu :items="blocks" class="ms-auto">
                <UButton
                    :label="t('Insert block')"
                    icon="i-lucide-layout-template"
                    size="xs"
                    color="neutral"
                    variant="ghost"
                    :disabled="!!collaboration && mode !== 'visual'"
                />
            </UDropdownMenu>
            <UButton
                :label="t('Insert image')"
                icon="i-lucide-image-plus"
                size="xs"
                color="neutral"
                variant="ghost"
                :disabled="!!collaboration && mode !== 'visual'"
                @click="openPicker"
            />
        </div>

        <UAlert
            v-if="!kept && mode === 'write'"
            color="warning"
            variant="subtle"
            icon="i-lucide-triangle-alert"
            :title="t('This body stays in Markdown')"
            :description="
                t(
                    'It uses Markdown the visual editor would change, such as a table or HTML, so it opens here to keep it as it is.',
                )
            "
            :close="{ 'aria-label': t('Close') }"
            @update:open="kept = true"
        />

        <BlockEditor
            v-if="mode === 'visual' && types"
            ref="visual"
            v-model="body"
            :types="types"
            :editable="checked && kept"
            :lang="lang"
            :collaboration="collaboration"
            @ready="check"
            @blur="emit('blur')"
        />

        <UTextarea
            v-show="mode === 'write'"
            ref="textarea"
            v-model="body"
            class="w-full font-mono"
            :rows="rows ?? 16"
            :lang="lang"
            :readonly="!!collaboration"
            @blur="emit('blur')"
        />

        <!-- previewHtml comes from the server's allowlist sanitizer, the same one the public site uses. -->
        <!-- eslint-disable-next-line vue/no-v-html -->
        <div
            v-if="mode === 'preview'"
            class="prose prose-zinc max-w-none rounded-md border border-default p-4 dark:prose-invert"
            :lang="lang"
            v-html="previewHtml"
        />

        <MediaPicker v-model:open="pickerOpen" :title="t('Insert image')" @choose="insert" />
    </div>
</template>
