<script setup lang="ts">
// "Search and sharing" on the page and entry forms: overrides for what search engines and link
// previews show. Every field is optional; the server falls back to the title, the excerpt and the
// generated card (src/support/seo.rs).
import { ref } from 'vue';
import MediaPicker from '@/admin/components/MediaPicker.vue';
import { useI18n } from '@/shared/i18n';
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
function openPicker(): void {
    pickerOpen.value = true;
}

function choose(item: MediaItem): void {
    props.form.seo_image_id = item.id;
    thumb.value = item.urls.thumb;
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

    <MediaPicker v-model:open="pickerOpen" :title="t('Share image')" images-only @choose="choose" />
</template>
