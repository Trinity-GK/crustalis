<script setup lang="ts">
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import { useForm } from '@inertiajs/vue3';
import { computed } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import MarkdownEditor from '@/admin/components/MarkdownEditor.vue';
import { useSiteUrl } from '@/admin/lib/site';
import { LANGUAGE_NAMES, useI18n } from '@/shared/i18n';
import type { CmsPage, PageTranslation, PendingChange } from '@/shared/types';

const props = defineProps<{
    page: CmsPage;
    locale: string;
    translation: PageTranslation | null;
    /** The current user's own waiting changes, to keep editing instead of the live text. */
    change?: PendingChange | null;
}>();

const { t } = useI18n();
const siteUrl = useSiteUrl();

const url = `/admin/pages/${props.page.id}/translations/${props.locale}`;

// Precognition: checked live by the same Rust rules as the save.
const startFrom = props.change ?? props.translation;

const form = useForm('put', url, {
    title: startFrom?.title ?? '',
    slug: startFrom?.slug ?? props.page.slug,
    excerpt: startFrom?.excerpt ?? '',
    body: startFrom?.body ?? '',
});

const language = LANGUAGE_NAMES[props.locale] ?? props.locale;

const saveConflict = computed(() => {
    const errors = form.errors as Record<string, string | undefined>;
    return errors.version ?? errors.lock;
});

function submit(): void {
    // `new`: there was no translation when the form opened, so one added meanwhile isn't replaced.
    form.transform((data) => ({
        ...data,
        version: props.translation?.updated_at ?? null,
        new: !props.translation,
    })).submit({
        preserveScroll: true,
    });
}

useUnsavedChanges(form);
</script>

<template>
    <form class="space-y-5" @submit.prevent="submit">
        <UAlert
            v-if="saveConflict"
            color="error"
            variant="subtle"
            icon="i-lucide-triangle-alert"
            :title="saveConflict"
            data-test="save-conflict"
        />
        <UAlert
            v-if="!translation"
            color="neutral"
            variant="subtle"
            icon="i-lucide-languages"
            :title="t('No :language version yet', { language })"
            :description="
                t(
                    'Readers in :language see the original until you add one. Status and publishing follow the original page.',
                    {
                        language,
                    },
                )
            "
        />

        <UFormField :label="t('Title')" name="title" required :error="form.errors.title">
            <UInput v-model="form.title" class="w-full" maxlength="255" :lang="locale" @blur="form.validate('title')" />
        </UFormField>

        <UFormField
            :label="t('Slug')"
            name="slug"
            required
            :help="t('Lowercase letters, numbers and dashes.')"
            :error="form.errors.slug"
        >
            <UInput
                v-model="form.slug"
                class="w-full"
                maxlength="255"
                :ui="{ base: 'ps-20' }"
                @blur="form.validate('slug')"
            >
                <template #leading>
                    <span class="text-sm text-muted">/{{ locale }}/pages/</span>
                </template>
            </UInput>
        </UFormField>

        <UFormField :label="t('Excerpt')" name="excerpt" :hint="t('Optional')" :error="form.errors.excerpt">
            <UTextarea
                v-model="form.excerpt"
                class="w-full"
                :rows="2"
                maxlength="500"
                :lang="locale"
                @blur="form.validate('excerpt')"
            />
        </UFormField>

        <UFormField :label="t('Body')" name="body" required :error="form.errors.body">
            <MarkdownEditor v-model="form.body" :lang="locale" @blur="form.validate('body')" />
        </UFormField>

        <div class="flex items-center gap-2">
            <UButton type="submit" :label="t('Save translation')" :loading="form.processing" />
            <UButton
                v-if="translation && page.status === 'published'"
                :label="t('View')"
                icon="i-lucide-eye"
                color="neutral"
                variant="outline"
                :to="siteUrl(`/${locale}/pages/${translation.path || translation.slug}`)"
                target="_blank"
            />
            <ConfirmDelete
                v-if="translation"
                :url="url"
                :title="t('Remove the :language translation?', { language })"
                :description="t('Readers in :language will see the original page again.', { language })"
            />
        </div>
    </form>
</template>
