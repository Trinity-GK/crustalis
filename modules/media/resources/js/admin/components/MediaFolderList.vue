<script setup lang="ts">
// The media library's folders as an indented list. Picking one opens it; on the Media page files
// dragged onto a folder (or onto "Media" for the top level) move there.
import { computed, ref } from 'vue';
import { folderTree } from '@modules/media/resources/js/admin/lib/media';
import { useI18n } from '@/shared/i18n';
import type { MediaFolder } from '@/shared/types';

const selected = defineModel<number | null>({ required: true });
const props = defineProps<{ folders: MediaFolder[]; droppable?: boolean }>();
const emit = defineEmits<{ drop: [folder: number | null, ids: number[]] }>();

const { t } = useI18n();
const rows = computed(() => folderTree(props.folders));
const over = ref<number | 'top' | null>(null);

function dropped(folder: number | null, event: DragEvent): void {
    over.value = null;
    const ids = JSON.parse(event.dataTransfer?.getData('application/x-media-ids') || '[]') as number[];
    if (ids.length) emit('drop', folder, ids);
}

function entryClass(active: boolean, hovered: boolean): string[] {
    return [
        'flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-start text-sm',
        active ? 'bg-elevated font-medium' : 'hover:bg-elevated/50',
        hovered ? 'ring-2 ring-primary' : '',
    ];
}
</script>

<template>
    <nav :aria-label="t('Folders')" class="space-y-0.5">
        <button
            type="button"
            :class="entryClass(selected === null, over === 'top')"
            :aria-current="selected === null ? 'true' : undefined"
            @click="selected = null"
            @dragover.prevent="droppable && (over = 'top')"
            @dragleave="over = null"
            @drop.prevent="droppable && dropped(null, $event)"
        >
            <UIcon name="i-lucide-library" class="size-4 shrink-0 text-muted" />
            <span class="truncate">{{ t('Media') }}</span>
        </button>
        <button
            v-for="{ folder, depth } in rows"
            :key="folder.id"
            type="button"
            :class="entryClass(selected === folder.id, over === folder.id)"
            :style="{ paddingInlineStart: `${0.5 + (depth + 1) * 0.875}rem` }"
            :aria-current="selected === folder.id ? 'true' : undefined"
            @click="selected = folder.id"
            @dragover.prevent="droppable && (over = folder.id)"
            @dragleave="over = null"
            @drop.prevent="droppable && dropped(folder.id, $event)"
        >
            <UIcon
                :name="selected === folder.id ? 'i-lucide-folder-open' : 'i-lucide-folder'"
                class="size-4 shrink-0 text-muted"
            />
            <span class="truncate">{{ folder.name }}</span>
        </button>
    </nav>
</template>
