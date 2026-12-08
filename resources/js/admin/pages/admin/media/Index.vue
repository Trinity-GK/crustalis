<script setup lang="ts">
import Image from '@/shared/components/Image.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { router, useForm } from '@inertiajs/vue3';
import { ref } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import type { MediaItem, Paginated } from '@/shared/types';
import { useI18n } from '@/shared/i18n';
import { fileType, isImage, mediaMarkdown } from '@/admin/lib/media';

defineProps<{ media: Paginated<MediaItem>; maxMegabytes: number }>();

const { t } = useI18n();
const toast = useToast();
const upload = useForm({ file: null as File | null, alt: '' });
const fileInput = ref<HTMLInputElement | null>(null);

function choose(event: Event): void {
    upload.file = (event.target as HTMLInputElement).files?.[0] ?? null;
}

function submit(): void {
    upload.post('/admin/media', {
        forceFormData: true,
        preserveScroll: true,
        onSuccess: () => {
            upload.reset();
            if (fileInput.value) fileInput.value.value = '';
        },
    });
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

function size(bytes: number): string {
    return bytes > 1024 * 1024 ? `${(bytes / 1024 / 1024).toFixed(1)} MB` : `${Math.round(bytes / 1024)} KB`;
}
</script>

<template>
    <PageMeta :title="t('Media')" />
    <UCard class="mb-6">
        <form class="flex flex-col gap-3 sm:flex-row sm:items-end" @submit.prevent="submit">
            <UFormField
                :label="t('File')"
                :help="
                    t(
                        'Images (JPEG, PNG, GIF, WebP; metadata like GPS is removed) or documents (PDF, Word, Excel, PowerPoint, OpenDocument, CSV, text, ZIP), up to :size MB.',
                        {
                            size: maxMegabytes,
                        },
                    )
                "
                :error="upload.errors.file"
                class="flex-1"
            >
                <input
                    ref="fileInput"
                    type="file"
                    accept="image/jpeg,image/png,image/gif,image/webp,.pdf,.docx,.xlsx,.pptx,.odt,.ods,.csv,.txt,.zip"
                    class="block w-full text-sm file:mr-3 file:rounded-md file:border-0 file:bg-primary file:px-3 file:py-1.5 file:text-white"
                    @change="choose"
                />
            </UFormField>
            <UFormField :label="t('Alt text')" :error="upload.errors.alt" class="flex-1">
                <UInput
                    v-model="upload.alt"
                    :placeholder="t('Describe the image, or name the document')"
                    class="w-full"
                    maxlength="255"
                />
            </UFormField>
            <UButton
                type="submit"
                :label="t('Upload')"
                icon="i-lucide-upload"
                :loading="upload.processing"
                :disabled="!upload.file"
            />
        </form>
        <UProgress v-if="upload.progress" :model-value="upload.progress.percentage" class="mt-3" />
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
