<script setup lang="ts">
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import { useForm } from '@inertiajs/vue3';
import { computed } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import ContentFields from '@modules/pages/resources/js/admin/components/ContentFields.vue';
import type { FieldValue } from '@modules/pages/resources/js/admin/lib/content-fields';
import MarkdownEditor from '@modules/pages/resources/js/admin/components/MarkdownEditor.vue';
import { useSiteUrl } from '@/admin/lib/site';
import { LANGUAGE_NAMES, useI18n } from '@/shared/i18n';
import type { CmsPage, ContentField, ContentFieldPreviews, PageTranslation, PendingChange } from '@/shared/types';

const props = defineProps<{
    page: CmsPage;
    locale: string;
    translation: PageTranslation | null;
    /** The current user's own waiting changes, to keep editing instead of the live text. */
    change?: PendingChange | null;
    /** The type's text fields, which each language has its own copy of; none for pages. */
    fields?: ContentField[];
    /** The type's site prefix, `pages` for pages. */
    prefix?: string;
    /** Names and thumbnails for the files and items a group's entries name. */
    previews?: ContentFieldPreviews;
}>();

const prefix = props.prefix ?? 'pages';
// None is required: one left empty shows the original's value.
const fields = (props.fields ?? []).map((field) => ({ ...field, required: false }));
const previews = props.previews ?? { media: {}, items: {} };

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
    fields: Object.fromEntries(
        fields.map((field) => [field.key, (savedFields()[field.key] as FieldValue | undefined) ?? startValue(field)]),
    ) as Record<string, FieldValue>,
});

function savedFields(): Record<string, unknown> {
    return parsed(startFrom?.fields);
}

function parsed(json: string | null | undefined): Record<string, unknown> {
    try {
        return JSON.parse(json ?? '{}') as Record<string, unknown>;
    } catch {
        return {};
    }
}

// A translation has a group's whole list, so a new one starts from the original's entries and
// the translator rewrites their text; a text field starts empty and falls back to the original.
function startValue(field: ContentField): FieldValue {
    if (field.kind !== 'group') return '';
    const original = parsed(props.page.fields)[field.key];
    return Array.isArray(original) ? (original as FieldValue) : [];
}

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
                :style="{ paddingInlineStart: `calc(${locale.length + prefix.length + 3}ch + 0.75rem)` }"
                @blur="form.validate('slug')"
            >
                <template #leading>
                    <span class="text-sm text-muted">/{{ locale }}/{{ prefix }}/</span>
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

        <ContentFields
            v-if="fields.length"
            v-model="form.fields"
            :fields="fields"
            :previews
            :errors="form.errors as Record<string, string | undefined>"
        />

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
                :to="siteUrl(`/${locale}/${prefix}/${translation.path || translation.slug}`)"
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
