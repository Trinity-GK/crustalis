<script setup lang="ts">
import Image from '@/shared/components/Image.vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { route } from '@/shared/routes';
import { router, useForm } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import MediaFraming from '@/admin/components/MediaFraming.vue';
import type { MediaItem, Paginated } from '@/shared/types';
import { useI18n } from '@/shared/i18n';
import { fileType, isImage, mediaMarkdown } from '@/admin/lib/media';

defineProps<{ media: Paginated<MediaItem>; maxMegabytes: number }>();

const { t } = useI18n();
const toast = useToast();
const upload = useForm({ file: null as File | null, alt: '' });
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

function saveAlt(item: MediaItem, alt: string): void {
    router.put(`/admin/media/${item.id}`, { alt }, { preserveScroll: true });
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

    <div v-if="media.data.length" class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
        <UCard v-for="item in media.data" :key="item.id" :ui="{ body: 'p-0 sm:p-0' }">
            <Image
                v-if="item.sources"
                :sources="item.sources"
                :alt="item.alt ?? ''"
                sizes="(min-width: 80rem) 20rem, (min-width: 64rem) 33vw, (min-width: 40rem) 50vw, 100vw"
                class="aspect-video w-full rounded-t-lg bg-muted object-cover"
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
                    <template v-if="isImage(item)">{{ item.width }}×{{ item.height }} · </template>{{ size(item.size) }}
                </p>
                <UInput
                    :model-value="item.alt ?? ''"
                    :placeholder="isImage(item) ? t('Alt text') : t('Link text')"
                    size="sm"
                    class="w-full"
                    @change="(event: Event) => saveAlt(item, (event.target as HTMLInputElement).value)"
                />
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
    <p v-else class="text-sm text-muted">{{ t('No files yet.') }}</p>

    <div v-if="media.last_page > 1" class="mt-4 flex justify-center">
        <UPagination
            :page="media.current_page"
            :total="media.total"
            :items-per-page="48"
            :to="(page: number) => `/admin/media?page=${page}`"
        />
    </div>
</template>
