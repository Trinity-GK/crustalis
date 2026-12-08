<script setup lang="ts">
// "Search and sharing" on the page and entry forms: overrides for what search engines and link
// previews show. Every field is optional; the server falls back to the title, the excerpt and the
// generated card (src/support/seo.rs).
import { useHttp } from '@inertiajs/vue3';
import { ref } from 'vue';
import { isImage } from '@/admin/lib/media';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { MediaItem } from '@/shared/types';

export type SeoForm = {
    seo_title: string;
    seo_description: string;
    seo_image_id: number | null;
    noindex: boolean;
};

const props = defineProps<{
    form: SeoForm & {
        errors: Partial<Record<string, string>>;
        // Method syntax, so any precognitive form fits whatever its own field names are.
        validate(field: 'seo_title' | 'seo_description'): unknown;
    };
    /** The chosen image's thumbnail when the form opens. */
    image: string | null;
}>();

const { t } = useI18n();

const open = ref(
    Boolean(props.form.seo_title || props.form.seo_description || props.form.seo_image_id || props.form.noindex),
);
const thumb = ref(props.image);
const pickerOpen = ref(false);
const images = ref<MediaItem[]>([]);
const library = useHttp<{ search: string }, MediaItem[]>('get', route('admin.media_library.index'), { search: '' });

async function loadImages(): Promise<void> {
    images.value = (await library.submit()).filter(isImage);
}

async function openPicker(): Promise<void> {
    pickerOpen.value = true;
    await loadImages();
}

function choose(item: MediaItem): void {
    props.form.seo_image_id = item.id;
    thumb.value = item.urls.thumb;
    pickerOpen.value = false;
}

function clear(): void {
    props.form.seo_image_id = null;
    thumb.value = null;
}
</script>

<template>
    <UCollapsible v-model:open="open" class="border-t border-default pt-5">
        <UButton
            :label="t('Search and sharing')"
            color="neutral"
            variant="ghost"
            class="-ms-2.5 font-semibold"
            :trailing-icon="open ? 'i-lucide-chevron-up' : 'i-lucide-chevron-down'"
        />

        <template #content>
            <div class="mt-3 space-y-5">
                <UFormField
                    :label="t('Search title')"
                    name="seo_title"
                    :hint="t('Optional')"
                    :help="t('Shown in search results and link previews. Leave empty to use the title.')"
                    :error="form.errors.seo_title"
                >
                    <UInput
                        v-model="form.seo_title"
                        maxlength="120"
                        class="w-full"
                        @blur="form.validate('seo_title')"
                    />
                </UFormField>

                <UFormField
                    :label="t('Meta description')"
                    name="seo_description"
                    :hint="t('Optional')"
                    :help="t('Leave empty to use the excerpt.')"
                    :error="form.errors.seo_description"
                >
                    <UTextarea
                        v-model="form.seo_description"
                        :rows="2"
                        maxlength="300"
                        class="w-full"
                        @blur="form.validate('seo_description')"
                    />
                </UFormField>

                <UFormField
                    :label="t('Share image')"
                    name="seo_image_id"
                    :help="t('Leave empty to use the generated card with the title.')"
                    :error="form.errors.seo_image_id"
                >
                    <div class="flex items-center gap-3">
                        <img v-if="thumb" :src="thumb" alt="" class="h-16 w-28 rounded-md object-cover" />
                        <UButton :label="t('Choose image')" color="neutral" variant="outline" @click="openPicker" />
                        <UButton
                            v-if="form.seo_image_id"
                            :label="t('Remove')"
                            color="neutral"
                            variant="ghost"
                            @click="clear"
                        />
                    </div>
                </UFormField>

                <UFormField name="noindex" :error="form.errors.noindex">
                    <USwitch
                        v-model="form.noindex"
                        :label="t('Hide from search engines')"
                        :description="t('Adds noindex and leaves it out of the sitemap. Visitors can still open it.')"
                    />
                </UFormField>
            </div>
        </template>
    </UCollapsible>

    <UModal v-model:open="pickerOpen" :title="t('Share image')" :ui="{ content: 'max-w-3xl' }">
        <template #body>
            <form class="mb-4 flex gap-2" @submit.prevent="loadImages">
                <UInput
                    v-model="library.search"
                    icon="i-lucide-search"
                    :placeholder="t('Search by name or alt text')"
                    class="flex-1"
                />
                <UButton type="submit" :label="t('Search')" color="neutral" variant="outline" />
            </form>

            <p v-if="!library.processing && images.length === 0" class="text-sm text-muted">
                {{ t('No files found. Upload them on the Media page.') }}
            </p>

            <div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
                <button
                    v-for="item in images"
                    :key="item.id"
                    type="button"
                    class="overflow-hidden rounded-md border border-default text-start hover:ring-2 hover:ring-primary"
                    @click="choose(item)"
                >
                    <img
                        :src="item.urls.thumb"
                        :alt="item.alt ?? ''"
                        class="aspect-video w-full object-cover"
                        loading="lazy"
                    />
                    <span class="block truncate p-1.5 text-xs text-muted">{{ item.alt || item.original_name }}</span>
                </button>
            </div>
        </template>
    </UModal>
</template>
