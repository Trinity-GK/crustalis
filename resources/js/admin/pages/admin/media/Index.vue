<script setup lang="ts">
import Image from '@/shared/components/Image.vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { route } from '@/shared/routes';
import { router, useForm, usePage } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import MediaFilterBar from '@/admin/components/MediaFilterBar.vue';
import MediaFolderActions from '@/admin/components/MediaFolderActions.vue';
import MediaFolderList from '@/admin/components/MediaFolderList.vue';
import MediaFraming from '@/admin/components/MediaFraming.vue';
import type { MediaFolder, MediaItem, Paginated } from '@/shared/types';
import { useI18n } from '@/shared/i18n';
import {
    fileType,
    filterQuery,
    filtersFromUrl,
    folderPath,
    folderTree,
    isImage,
    mediaMarkdown,
} from '@/admin/lib/media';

const props = defineProps<{ media: Paginated<MediaItem>; folders: MediaFolder[]; maxMegabytes: number }>();

const { t } = useI18n();
const toast = useToast();
const upload = useForm({ file: null as File | null, alt: '', folder_id: null as number | null });

// The folder, search and filters live in the URL, so a reload or a shared link opens the same view.
const filters = ref(filtersFromUrl(usePage().url.split('?')[1] ?? ''));

function apply(): void {
    selected.value = [];
    router.get('/admin/media', filterQuery(filters.value), {
        preserveState: true,
        preserveScroll: true,
        replace: true,
    });
}

watch(() => filters.value.folder, apply);

const path = computed(() => folderPath(props.folders, filters.value.folder));

// Several files at once: tick them, then move them with the menu or drag them onto a folder.
const selected = ref<number[]>([]);
const allSelected = computed(
    () => props.media.data.length > 0 && props.media.data.every((item) => selected.value.includes(item.id)),
);

function toggleAll(): void {
    selected.value = allSelected.value ? [] : props.media.data.map((item) => item.id);
}

function toggle(id: number, on: boolean): void {
    selected.value = on ? [...selected.value, id] : selected.value.filter((other) => other !== id);
}

function move(ids: number[], folder: number | null): void {
    router.post(
        '/admin/media/moves',
        { ids, folder_id: folder },
        { preserveScroll: true, onSuccess: () => (selected.value = []) },
    );
}

const moveTargets = computed(() => [
    { label: t('Media (top level)'), onSelect: () => move(selected.value, null) },
    ...folderTree(props.folders).map(({ folder, depth }) => ({
        label: `${'— '.repeat(depth)}${folder.name}`,
        onSelect: () => move(selected.value, folder.id),
    })),
]);

// Dragging a ticked file carries every ticked file; dragging another one carries just that one.
function dragStart(item: MediaItem, event: DragEvent): void {
    const ids = selected.value.includes(item.id) ? selected.value : [item.id];
    event.dataTransfer?.setData('application/x-media-ids', JSON.stringify(ids));
    if (event.dataTransfer) event.dataTransfer.effectAllowed = 'move';
}

function pageUrl(page: number): string {
    return `/admin/media?${new URLSearchParams({ ...filterQuery(filters.value), page: String(page) })}`;
}

function usedOn(item: MediaItem): string {
    return item.usages.map((usage) => usage.label).join(', ');
}
const files = ref<File[]>([]);
// While a batch uploads: which file (1-based) of how many, and the ones the server refused.
const current = ref(0);
const total = ref(0);
const failures = ref<string[]>([]);
const failureTitle = computed(() => t("Some files weren't uploaded"));
const failureList = computed(() => failures.value.join('\n'));

// One request per file, one after another, so each gets the same checks and limits as a single
// upload, and a refused file doesn't stop the rest. The alt text only applies to a single file;
// a batch gets theirs below, per item.
async function submit(): Promise<void> {
    const batch = [...files.value];
    failures.value = [];
    total.value = batch.length;

    for (const [index, file] of batch.entries()) {
        current.value = index + 1;
        upload.file = file;
        upload.folder_id = filters.value.folder;
        if (batch.length > 1) upload.alt = '';
        await new Promise<void>((resolve) =>
            upload.post('/admin/media', {
                forceFormData: true,
                preserveScroll: true,
                onError: (errors) =>
                    failures.value.push(`${file.name}: ${errors.file ?? errors.alt ?? t('Upload failed.')}`),
                onFinish: () => resolve(),
            }),
        );
    }

    files.value = [];
    upload.reset();
    upload.clearErrors();
    total.value = 0;
}

function save(item: MediaItem, changes: { alt?: string; caption?: string }): void {
    router.put(
        `/admin/media/${item.id}`,
        { alt: item.alt ?? '', caption: item.caption ?? '', ...changes },
        { preserveScroll: true },
    );
}

async function copyMarkdown(item: MediaItem): Promise<void> {
    await navigator.clipboard.writeText(mediaMarkdown(item));
    toast.add({
        title: t('Markdown copied'),
        description: t('Paste it into a page body.'),
        icon: 'i-lucide-clipboard-check',
    });
}

const preparing = ref(false);

// Makes every image's copies for phones, tablets and screens in the background, so visitors never
// wait for one to be made.
function prepareSizes(): void {
    router.post(
        route('admin.media_sizes.store'),
        {},
        {
            preserveScroll: true,
            onStart: () => (preparing.value = true),
            onFinish: () => (preparing.value = false),
        },
    );
}

function size(bytes: number): string {
    return bytes > 1024 * 1024 ? `${(bytes / 1024 / 1024).toFixed(1)} MB` : `${Math.round(bytes / 1024)} KB`;
}
</script>

<template>
    <PageMeta :title="t('Media')" />
    <PageActions>
        <UTooltip :text="t('Make all image sizes for phones, tablets and screens now, so pages load fast.')">
            <UButton
                :label="t('Prepare sizes')"
                icon="i-lucide-images"
                color="neutral"
                variant="outline"
                :loading="preparing"
                @click="prepareSizes"
            />
        </UTooltip>
    </PageActions>
    <UCard class="mb-6">
        <form class="space-y-3" @submit.prevent="submit">
            <UFileUpload
                v-model="files"
                multiple
                layout="list"
                :file-image="false"
                :disabled="upload.processing"
                accept="image/jpeg,image/png,image/gif,image/webp,.pdf,.docx,.xlsx,.pptx,.odt,.ods,.csv,.txt,.zip"
                icon="i-lucide-upload"
                :label="t('Drop files here or click to choose')"
                :description="
                    t(
                        'Images (JPEG, PNG, GIF, WebP; metadata like GPS is removed) or documents (PDF, Word, Excel, PowerPoint, OpenDocument, CSV, text, ZIP), up to :size MB each.',
                        { size: maxMegabytes },
                    )
                "
                class="w-full"
            />
            <div class="flex flex-col gap-3 sm:flex-row sm:items-end">
                <UFormField
                    :label="t('Alt text')"
                    :help="
                        files.length > 1 ? t('For several files, add alt text to each one after uploading.') : undefined
                    "
                    :error="upload.errors.alt"
                    class="flex-1"
                >
                    <UInput
                        v-model="upload.alt"
                        :placeholder="t('Describe the image, or name the document')"
                        :disabled="files.length > 1"
                        class="w-full"
                        maxlength="255"
                    />
                </UFormField>
                <UButton
                    type="submit"
                    :label="files.length > 1 ? t('Upload :count files', { count: files.length }) : t('Upload')"
                    icon="i-lucide-upload"
                    :loading="upload.processing"
                    :disabled="!files.length"
                />
            </div>
        </form>
        <div v-if="upload.processing" class="mt-3 space-y-1">
            <p v-if="total > 1" class="text-sm text-muted">
                {{ t('Uploading :current of :total…', { current, total }) }}
            </p>
            <UProgress :model-value="upload.progress?.percentage ?? 0" />
        </div>
        <UAlert
            v-if="failures.length"
            class="mt-3"
            color="error"
            variant="subtle"
            icon="i-lucide-circle-alert"
            :title="failureTitle"
            :description="failureList"
            :ui="{ description: 'whitespace-pre-line' }"
        />
    </UCard>

    <div class="flex flex-col gap-6 lg:flex-row">
        <aside class="space-y-3 lg:w-56 lg:shrink-0">
            <MediaFolderActions
                :folders="folders"
                :current="filters.folder"
                @deleted="(parent) => (filters.folder = parent)"
            />
            <MediaFolderList
                v-model="filters.folder"
                :folders="folders"
                droppable
                @drop="(folder, ids) => move(ids, folder)"
            />
        </aside>
        <div class="min-w-0 flex-1 space-y-4">
            <UBreadcrumb
                :items="[
                    { label: t('Media'), onClick: () => (filters.folder = null) },
                    ...path.map((folder) => ({ label: folder.name, onClick: () => (filters.folder = folder.id) })),
                ]"
            />
            <MediaFilterBar v-model="filters" @change="apply" />
            <div v-if="media.data.length" class="flex flex-wrap items-center gap-3 text-sm">
                <UCheckbox
                    :model-value="allSelected"
                    :label="selected.length ? t(':count selected', { count: selected.length }) : t('Select all')"
                    @update:model-value="toggleAll"
                />
                <UDropdownMenu v-if="selected.length" :items="moveTargets">
                    <UButton
                        :label="t('Move to…')"
                        icon="i-lucide-folder-input"
                        size="sm"
                        color="neutral"
                        variant="outline"
                    />
                </UDropdownMenu>
                <span v-if="!selected.length" class="text-muted">{{
                    t('Drag files onto a folder to move them.')
                }}</span>
            </div>
            <div v-if="media.data.length" class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
                <UCard
                    v-for="item in media.data"
                    :key="item.id"
                    :ui="{ body: 'relative p-0 sm:p-0' }"
                    :class="selected.includes(item.id) ? 'ring-2 ring-primary' : ''"
                    draggable="true"
                    @dragstart="dragStart(item, $event)"
                >
                    <UCheckbox
                        :model-value="selected.includes(item.id)"
                        :aria-label="t('Select :name', { name: item.original_name })"
                        class="absolute start-2 top-2 z-10 rounded bg-default/80 p-1"
                        @update:model-value="(on: boolean | 'indeterminate') => toggle(item.id, on === true)"
                    />
                    <Image
                        v-if="item.sources"
                        :sources="item.sources"
                        :alt="item.alt ?? ''"
                        preset="thumbnail"
                        class="rounded-t-lg bg-muted"
                    />
                    <a
                        v-else
                        :href="item.urls.original"
                        target="_blank"
                        rel="noopener"
                        class="flex aspect-video w-full flex-col items-center justify-center gap-1 rounded-t-lg bg-muted"
                    >
                        <UIcon name="i-lucide-file-text" class="size-10 text-muted" />
                        <span class="text-sm font-medium text-muted">{{ fileType(item) }}</span>
                    </a>
                    <div class="space-y-2 p-3">
                        <p class="truncate text-sm font-medium" :title="item.original_name">{{ item.original_name }}</p>
                        <p class="text-xs text-muted">
                            <template v-if="isImage(item)">{{ item.width }}×{{ item.height }} · </template
                            >{{ size(item.size) }}
                        </p>
                        <UInput
                            :model-value="item.alt ?? ''"
                            :placeholder="isImage(item) ? t('Alt text') : t('Link text')"
                            :aria-label="isImage(item) ? t('Alt text') : t('Link text')"
                            size="sm"
                            class="w-full"
                            @change="(event: Event) => save(item, { alt: (event.target as HTMLInputElement).value })"
                        />
                        <UInput
                            :model-value="item.caption ?? ''"
                            :placeholder="t('Caption')"
                            :aria-label="t('Caption')"
                            size="sm"
                            class="w-full"
                            @change="
                                (event: Event) => save(item, { caption: (event.target as HTMLInputElement).value })
                            "
                        />
                        <p class="truncate text-xs text-muted" :title="usedOn(item)">
                            <UIcon name="i-lucide-link" class="size-3 align-[-1px]" />
                            {{ item.usages.length ? t('Used in: :places', { places: usedOn(item) }) : t('Not used') }}
                        </p>
                        <div class="flex justify-between">
                            <UButton
                                :label="t('Copy Markdown')"
                                icon="i-lucide-clipboard"
                                size="xs"
                                color="neutral"
                                variant="ghost"
                                @click="copyMarkdown(item)"
                            />
                            <MediaFraming v-if="isImage(item)" :item="item" />
                            <ConfirmDelete
                                :url="`/admin/media/${item.id}`"
                                :title="t('Delete :name?', { name: item.original_name })"
                                :description="
                                    isImage(item)
                                        ? t('Pages that use this image will show a broken image.')
                                        : t('Links to this file in pages will stop working.')
                                "
                            />
                        </div>
                    </div>
                </UCard>
            </div>
            <p v-else class="text-sm text-muted">{{ t('No files here.') }}</p>
        </div>
    </div>

    <div v-if="media.last_page > 1" class="mt-4 flex justify-center">
        <UPagination :page="media.current_page" :total="media.total" :items-per-page="48" :to="pageUrl" />
    </div>
</template>
