<script setup lang="ts">
// The page body editor: Markdown with a live preview rendered by the server (exactly as the site
// renders it) and an image picker for the media library. Both talk to JSON endpoints through
// Inertia's useHttp with response types generated from Rust, the way Nuxt pages use useFetch.
import { useHttp } from '@inertiajs/vue3';
import { computed, ref, useTemplateRef } from 'vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import MediaPicker from '@/admin/components/MediaPicker.vue';
import { mediaMarkdown } from '@/admin/lib/media';
import type { MarkdownPreview, MediaItem } from '@/shared/types';

defineProps<{ rows?: number; lang?: string }>();
const body = defineModel<string>({ required: true });
const emit = defineEmits<{ blur: [] }>();

const { t } = useI18n();

const mode = ref<'write' | 'preview'>('write');
const previewHtml = ref('');
const preview = useHttp<{ body: string }, MarkdownPreview>('post', route('admin.markdown_previews.store'), {
    body: '',
});

async function showPreview(): Promise<void> {
    mode.value = 'preview';
    preview.body = body.value;
    previewHtml.value = (await preview.submit()).html;
}

const pickerOpen = ref(false);

function openPicker(): void {
    pickerOpen.value = true;
}

const textarea = useTemplateRef<{ textareaRef?: HTMLTextAreaElement }>('textarea');

/** Inserts the image's (or the document link's) Markdown at the cursor (or at the end) and returns to writing. */
function insert(item: MediaItem): void {
    insertText(mediaMarkdown(item));
}

// Page blocks (src/support/blocks.rs): fenced blocks the server renders as a hero, call to action or gallery.
const blocks = computed(() => [
    [
        {
            label: t('Hero'),
            icon: 'i-lucide-panel-top',
            onSelect: () =>
                insertText(
                    [
                        '```hero',
                        `title: ${t('Headline')}`,
                        `text: ${t('A sentence or two about it.')}`,
                        'image: ',
                        `button: ${t('Get in touch')} | /contact`,
                        '```',
                    ].join('\n'),
                ),
        },
        {
            label: t('Call to action'),
            icon: 'i-lucide-megaphone',
            onSelect: () =>
                insertText(
                    [
                        '```cta',
                        `title: ${t('Ready to start?')}`,
                        `text: ${t('One line on why.')}`,
                        `button: ${t('Get in touch')} | /contact`,
                        '```',
                    ].join('\n'),
                ),
        },
        {
            label: t('Gallery'),
            icon: 'i-lucide-images',
            onSelect: () =>
                insertText(
                    ['```gallery', `/storage/media/... | ${t('Caption')}`, '/storage/media/...', '```'].join('\n'),
                ),
        },
    ],
]);

function insertText(markdown: string): void {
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
                :label="t('Write')"
                size="xs"
                :color="mode === 'write' ? 'primary' : 'neutral'"
                :variant="mode === 'write' ? 'soft' : 'ghost'"
                @click="mode = 'write'"
            />
            <UButton
                :label="t('Preview')"
                size="xs"
                :color="mode === 'preview' ? 'primary' : 'neutral'"
                :variant="mode === 'preview' ? 'soft' : 'ghost'"
                :loading="preview.processing"
                @click="showPreview"
            />
            <UDropdownMenu :items="blocks" class="ms-auto">
                <UButton
                    :label="t('Insert block')"
                    icon="i-lucide-layout-template"
                    size="xs"
                    color="neutral"
                    variant="ghost"
                />
            </UDropdownMenu>
            <UButton
                :label="t('Insert image')"
                icon="i-lucide-image-plus"
                size="xs"
                color="neutral"
                variant="ghost"
                @click="openPicker"
            />
        </div>

        <UTextarea
            v-show="mode === 'write'"
            ref="textarea"
            v-model="body"
            class="w-full font-mono"
            :rows="rows ?? 16"
            :lang="lang"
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
