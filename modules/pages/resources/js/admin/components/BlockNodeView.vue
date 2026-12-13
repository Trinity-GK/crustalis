<script setup lang="ts">
// A block in the visual editor: a card with its preview, rendered by the server as the site shows
// it, and buttons to edit it in its form or remove it.
import { useHttp } from '@inertiajs/vue3';
import { NodeViewWrapper, nodeViewProps } from '@tiptap/vue-3';
import { computed, onMounted, ref, watch } from 'vue';
import BlockForm from '@modules/pages/resources/js/admin/components/BlockForm.vue';
import { fence, isBlank, opening } from '@modules/pages/resources/js/admin/lib/blocks';
import type { BlockNodeStorage } from '@modules/pages/resources/js/admin/lib/block-node';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { BlockType, MarkdownPreview } from '@/shared/types';

const props = defineProps(nodeViewProps);
const { t } = useI18n();

const kind = computed<string>(() => props.node.attrs.kind);
const source = computed<string>(() => props.node.attrs.source);
const type = computed<BlockType>(
    () =>
        (props.extension.options.types as BlockType[]).find((candidate) => candidate.kind === kind.value) ?? {
            kind: kind.value,
            label: kind.value,
            icon: 'i-lucide-square-dashed',
            fields: [],
            images: false,
            example: '',
        },
);

const html = ref('');
const preview = useHttp<{ body: string }, MarkdownPreview>('post', route('pages.admin.markdown_previews.store'), {
    body: '',
});

async function render(): Promise<void> {
    preview.body = fence(kind.value, source.value);
    html.value = (await preview.submit()).html;
}

onMounted(render);
watch(source, render);

const editing = ref(false);

// In a shared editor, someone else may have this block's form open: the whole block is one value,
// so the last form saved wins, and others wait.
const blocks = (props.editor.storage as unknown as Record<string, BlockNodeStorage | undefined>).cmsBlock;
const editingBy = computed(() => blocks?.others.value.find((other) => other.pos === props.getPos())?.name ?? null);
watch(editing, (open) => blocks?.opened(open ? (props.getPos() ?? null) : null));

onMounted(() => {
    // A block just added from the menu opens its form at once.
    if (!opening.next) return;
    opening.next = false;
    if (isBlank(source.value) && (type.value.fields.length > 0 || type.value.images)) editing.value = true;
});

function save(next: string): void {
    props.updateAttributes({ source: next });
}
</script>

<template>
    <NodeViewWrapper
        class="my-4 overflow-hidden rounded-lg border bg-default not-prose"
        :class="selected ? 'border-primary ring-2 ring-primary/30' : 'border-default'"
        data-testid="block"
    >
        <div class="flex items-center gap-2 border-b border-default bg-elevated/50 px-3 py-1.5" data-drag-handle>
            <UIcon :name="type.icon" class="size-4 text-muted" />
            <span class="text-sm font-medium">{{ t(type.label) }}</span>
            <div class="ms-auto flex items-center gap-1">
                <UBadge
                    v-if="editingBy"
                    :label="t(':name is editing this block', { name: editingBy })"
                    icon="i-lucide-pencil-line"
                    color="info"
                    variant="subtle"
                    size="sm"
                    data-testid="block-editing-by"
                />
                <UButton
                    :label="t('Edit')"
                    icon="i-lucide-pencil"
                    size="xs"
                    color="neutral"
                    variant="ghost"
                    :disabled="!!editingBy"
                    @click="editing = true"
                />
                <UButton
                    icon="i-lucide-trash-2"
                    size="xs"
                    color="neutral"
                    variant="ghost"
                    :aria-label="t('Remove block')"
                    @click="deleteNode"
                />
            </div>
        </div>

        <!-- The server's preview, through the same sanitizer as the public site. Not editable here. -->
        <!-- eslint-disable-next-line vue/no-v-html -->
        <div v-if="html" class="pointer-events-none prose prose-zinc max-w-none p-4 dark:prose-invert" v-html="html" />
        <p v-else class="p-4 text-sm text-muted">
            {{ preview.processing ? t('Loading…') : t('This block is empty.') }}
        </p>

        <BlockForm v-model:open="editing" :type="type" :source="source" @save="save" />
    </NodeViewWrapper>
</template>
