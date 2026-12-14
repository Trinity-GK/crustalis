<script setup lang="ts">
// Choosing a file from the media library inside a form (the editor's "Insert media", the share
// image): the same folders, search and filters as the Media page, and where each file is used.
import { ref, watch } from 'vue';
import MediaFolderList from '@modules/media/resources/js/admin/components/MediaFolderList.vue';
import MediaFilterBar from '@modules/media/resources/js/admin/components/MediaFilterBar.vue';
import { emptyFilters, fileType, filterQuery, folderPath, isImage } from '@modules/media/resources/js/admin/lib/media';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { MediaFolder, MediaItem, MediaLibrary } from '@/shared/types';

const open = defineModel<boolean>('open', { required: true });
const props = defineProps<{ title: string; imagesOnly?: boolean }>();
const emit = defineEmits<{ choose: [item: MediaItem] }>();

const { t } = useI18n();
const filters = ref(emptyFilters());
const folders = ref<MediaFolder[]>([]);
const items = ref<MediaItem[]>([]);
const loading = ref(false);
const failed = ref(false);

async function load(): Promise<void> {
    loading.value = true;
    failed.value = false;
    const query = filterQuery(filters.value);
    if (props.imagesOnly) query.kind = 'image';
    try {
        const response = await fetch(`${route('pages.admin.media_library.index')}?${new URLSearchParams(query)}`, {
            headers: { Accept: 'application/json' },
        });
        if (!response.ok) throw new Error(String(response.status));
        const library = (await response.json()) as MediaLibrary;
        folders.value = library.folders;
        items.value = library.items;
    } catch {
        failed.value = true;
    } finally {
        loading.value = false;
    }
}

watch(open, (isOpen) => isOpen && load(), { immediate: true });
watch(() => filters.value.folder, load);

function choose(item: MediaItem): void {
    emit('choose', item);
    open.value = false;
}

function usedOn(item: MediaItem): string {
    return item.usages.map((usage) => usage.label).join('\n');
}
</script>

<template>
    <UModal v-model:open="open" :title="title" :ui="{ content: 'max-w-5xl' }">
        <template #body>
            <div class="flex flex-col gap-4 md:flex-row">
                <MediaFolderList v-model="filters.folder" :folders="folders" class="md:w-48 md:shrink-0" />
                <div class="min-w-0 flex-1 space-y-3">
                    <UBreadcrumb
                        :items="[
                            { label: t('Media'), onClick: () => (filters.folder = null) },
                            ...folderPath(folders, filters.folder).map((folder) => ({
                                label: folder.name,
                                onClick: () => (filters.folder = folder.id),
                            })),
                        ]"
                    />
                    <MediaFilterBar v-model="filters" :images-only="imagesOnly" @change="load" />

                    <p v-if="failed" class="text-sm text-error">{{ t("The media library couldn't be loaded.") }}</p>
                    <p v-else-if="!loading && items.length === 0" class="text-sm text-muted">
                        {{ t('No files found. Upload them on the Media page.') }}
                    </p>

                    <div class="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-4">
                        <button
                            v-for="item in items"
                            :key="item.id"
                            type="button"
                            class="overflow-hidden rounded-md border border-default text-start hover:ring-2 hover:ring-primary"
                            @click="choose(item)"
                        >
                            <img
                                v-if="isImage(item)"
                                :src="item.urls.thumb"
                                :alt="item.alt ?? ''"
                                class="aspect-video w-full object-cover"
                                loading="lazy"
                            />
                            <span
                                v-else
                                class="flex aspect-video w-full items-center justify-center bg-muted text-sm text-muted"
                            >
                                {{ fileType(item) }}
                            </span>
                            <span class="block truncate px-1.5 pt-1.5 text-xs">{{
                                item.alt || item.original_name
                            }}</span>
                            <span class="block truncate px-1.5 pb-1.5 text-xs text-muted" :title="usedOn(item)">
                                {{
                                    item.usages.length
                                        ? t('Used in :count places', { count: item.usages.length })
                                        : t('Not used')
                                }}
                            </span>
                        </button>
                    </div>
                </div>
            </div>
        </template>
    </UModal>
</template>
