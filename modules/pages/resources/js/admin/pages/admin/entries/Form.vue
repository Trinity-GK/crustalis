<script setup lang="ts">
import EditLock from '@modules/pages/resources/js/admin/components/EditLock.vue';
import ContentChecks from '@modules/pages/resources/js/admin/components/ContentChecks.vue';
import ContentFields from '@modules/pages/resources/js/admin/components/ContentFields.vue';
import { emptyValue, type FieldValue } from '@modules/pages/resources/js/admin/lib/content-fields';
import SeoFields from '@modules/pages/resources/js/admin/components/SeoFields.vue';
import ModulePanels from '@modules/pages/resources/js/admin/components/ModulePanels.vue';
import { confirmDiscardingChanges, useUnsavedChanges } from '@/admin/lib/unsaved';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import PageTranslationForm from '@modules/pages/resources/js/admin/components/PageTranslationForm.vue';
import type { TabsItem } from '@nuxt/ui';
import { router, useForm } from '@inertiajs/vue3';
import { computed, provide, ref, useTemplateRef } from 'vue';
import { editorForm } from '@modules/pages/resources/js/admin/lib/editor-form';
import MarkdownEditor from '@modules/pages/resources/js/admin/components/MarkdownEditor.vue';
import { useSiteUrl } from '@/admin/lib/site';
import { LANGUAGE_NAMES, useI18n } from '@/shared/i18n';
import { useSlugSuggestion } from '@modules/pages/resources/js/admin/lib/slug-suggestion';
import LocalTime from '@/shared/components/LocalTime.vue';
import type {
    CmsPage,
    ContentFieldPreviews,
    ContentType,
    LockClaim,
    PageRevision,
    PageStatus,
    PageTranslation,
    Problem,
} from '@/shared/types';

const props = defineProps<{
    contentType: ContentType;
    entry: CmsPage | null;
    values: Record<string, unknown>;
    previews: ContentFieldPreviews;
    revisions: PageRevision[];
    translations?: PageTranslation[];
    translationRevisions?: PageRevision[];
    languages?: { original: string; translations: string[] };
    tags: string[];
    canPublish: boolean;
    canEdit: boolean;
    seoImage: string | null;
    panels?: Record<string, unknown>;
    lock?: LockClaim;
    checks: Problem[];
    blockPublishingWithErrors: boolean;
}>();

// Whether this editor holds the page's lock and may save (always, for a new item), and whether the
// form is read-only because someone else is editing.
const lockHeld = ref(true);
const readOnly = ref(false);

const { t, locale } = useI18n();
const siteUrl = useSiteUrl();
const base = `/admin/content/${props.contentType.key}`;

const form = useForm(props.entry ? 'put' : 'post', props.entry ? `${base}/${props.entry.id}` : base, {
    title: props.entry?.title ?? '',
    slug: props.entry?.slug ?? '',
    excerpt: props.entry?.excerpt ?? '',
    body: props.entry?.body ?? '',
    status: (props.entry?.status ?? 'draft') as PageStatus,
    published_at: toLocalInput(props.entry?.published_at ?? null),
    seo_title: props.entry?.seo_title ?? '',
    seo_description: props.entry?.seo_description ?? '',
    seo_image_id: props.entry?.seo_image_id ?? null,
    noindex: props.entry?.noindex ?? false,
    tags: [...props.tags],
    fields: Object.fromEntries(
        props.contentType.fields.map((field) => [
            field.key,
            (props.values[field.key] as FieldValue | undefined) ?? emptyValue(field),
        ]),
    ) as Record<string, FieldValue>,
});
provide(editorForm, form);

// `datetime-local` shows and edits the time in the editor's own zone; the server gets UTC.
function toLocalInput(value: string | null): string {
    if (!value) return '';
    const date = new Date(value);
    return new Date(date.getTime() - date.getTimezoneOffset() * 60_000).toISOString().slice(0, 16);
}

function toUtc(value: string): string | null {
    return value ? new Date(value).toISOString().replace(/\.\d{3}Z$/, 'Z') : null;
}

const statuses = computed(() => [
    { label: t('Draft'), value: 'draft' },
    { label: t('Published'), value: 'published' },
]);

const scheduled = computed(
    () => form.status === 'published' && form.published_at !== '' && new Date(form.published_at) > new Date(),
);

const slugTouched = ref(props.entry !== null);

const slugs = useSlugSuggestion(props.contentType.key, (slug) => {
    if (!slugTouched.value) form.slug = slug;
});

function onTitleInput(): void {
    if (!slugTouched.value) slugs.suggest(form.title);
}

function languageName(code: string): string {
    return LANGUAGE_NAMES[code] ?? code;
}

// The original first, then a tab per language the item can be translated into, once it's saved.
const tabs = computed<TabsItem[]>(() =>
    props.entry && props.languages
        ? [
              { label: languageName(props.languages.original), value: 'original' },
              ...props.languages.translations.map((code) => ({
                  label: languageName(code),
                  value: code,
                  icon: translationFor(code) ? 'i-lucide-check' : 'i-lucide-plus',
              })),
          ]
        : [],
);

const activeTab = ref('original');

function translationFor(code: string): PageTranslation | null {
    return (props.translations ?? []).find((translation) => translation.locale === code) ?? null;
}

// Each language keeps its own text fields; the rest are shared with the original.
// The same as `ContentType::translatable` on the server: text fields, and groups with any.
const TEXT = ['text', 'long_text', 'markdown'];
const translatableFields = computed(() =>
    props.contentType.fields.filter(
        (field) =>
            TEXT.includes(field.kind) ||
            (field.kind === 'group' && field.fields.some((sub) => TEXT.includes(sub.kind))),
    ),
);

const shownRevisions = computed(() =>
    activeTab.value === 'original'
        ? props.revisions
        : (props.translationRevisions ?? []).filter((revision) => revision.locale === activeTab.value),
);

function restore(revision: PageRevision): void {
    if (!props.entry || !confirmDiscardingChanges()) return;
    router.put(
        `/admin/pages/${props.entry.id}/revisions/${revision.id}`,
        {},
        { preserveScroll: true, preserveState: false },
    );
}

// Errors about the save itself rather than a field: someone else holds the lock or saved first.
const saveConflict = computed(() => {
    const errors = form.errors as Record<string, string | undefined>;
    return errors.version ?? errors.lock;
});

const problems = ref<Problem[]>(props.checks);
const checksPanel = useTemplateRef<InstanceType<typeof ContentChecks>>('checksPanel');

async function onTitleBlur(): Promise<void> {
    await slugs.settled();
    form.validate({ only: slugTouched.value ? ['title'] : ['title', 'slug'] });
}

async function submit(): Promise<void> {
    await slugs.settled();
    const save = () =>
        form
            .transform((data) => ({
                ...data,
                published_at: toUtc(data.published_at),
                version: props.entry?.updated_at ?? null,
            }))
            // A new entry opens in its editor, the same component: it starts from the saved entry.
            .submit({ preserveScroll: true, ...(props.entry ? {} : { preserveState: 'errors' as const }) });
    if (checksPanel.value) checksPanel.value.guard(form.status === 'published', save);
    else save();
}

useUnsavedChanges(form);
</script>

<template>
    <PageMeta :title="entry ? t('Edit: :title', { title: entry.title }) : t(contentType.plural)" />
    <PageActions>
        <UButton
            v-if="entry"
            :label="t('View')"
            icon="i-lucide-eye"
            color="neutral"
            variant="outline"
            :to="siteUrl(`/${contentType.prefix}/${entry.slug}`)"
            target="_blank"
        />
    </PageActions>

    <EditLock
        v-if="entry && lock"
        v-model:held="lockHeld"
        v-model:read-only="readOnly"
        :page-id="entry.id"
        :lock="lock"
    />

    <UTabs
        v-if="tabs.length > 1"
        v-model="activeTab"
        :items="tabs"
        variant="link"
        :content="false"
        class="mb-6 max-w-3xl"
    />

    <div v-if="entry && activeTab !== 'original'" class="max-w-3xl">
        <PageTranslationForm
            :key="activeTab"
            :page="entry"
            :locale="activeTab"
            :translation="translationFor(activeTab)"
            :fields="translatableFields"
            :previews
            :prefix="contentType.prefix"
        />
    </div>

    <form v-show="activeTab === 'original'" class="max-w-3xl space-y-5" @submit.prevent="submit">
        <fieldset :disabled="readOnly || !canEdit" class="min-w-0 space-y-5">
            <UAlert
                v-if="!canEdit"
                color="info"
                variant="subtle"
                icon="i-lucide-lock"
                :title="t('This is live, and your role can\'t change live :type.', { type: t(contentType.plural) })"
                :description="t('Ask an editor to make the change, or to unpublish it so you can edit the draft.')"
            />
            <UAlert
                v-if="saveConflict"
                color="error"
                variant="subtle"
                icon="i-lucide-triangle-alert"
                :title="saveConflict"
                data-test="save-conflict"
            />
            <UFormField :label="t('Title')" name="title" required :error="form.errors.title">
                <UInput
                    v-model="form.title"
                    class="w-full"
                    maxlength="255"
                    @update:model-value="onTitleInput"
                    @blur="onTitleBlur"
                />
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
                    :style="{ paddingInlineStart: `calc(${contentType.prefix.length + 2}ch + 0.75rem)` }"
                    @update:model-value="slugTouched = true"
                    @blur="form.validate('slug')"
                >
                    <template #leading>
                        <span class="text-sm text-muted">/{{ contentType.prefix }}/</span>
                    </template>
                </UInput>
            </UFormField>

            <UFormField :label="t('Excerpt')" name="excerpt" :hint="t('Optional')" :error="form.errors.excerpt">
                <UTextarea v-model="form.excerpt" class="w-full" :rows="2" maxlength="500" />
            </UFormField>

            <ContentFields
                v-model="form.fields"
                :fields="contentType.fields"
                :previews="previews"
                :errors="form.errors as Record<string, string | undefined>"
                :disabled="readOnly"
            />

            <UFormField :label="t('Body')" name="body" required :error="form.errors.body">
                <MarkdownEditor v-model="form.body" @blur="form.validate('body')" />
            </UFormField>

            <UFormField :label="t('Tags')" name="tags" :error="form.errors.tags">
                <UInputTags v-model="form.tags" :max="10" class="w-full max-w-md" />
            </UFormField>

            <UFormField
                :label="t('Status')"
                name="status"
                :help="canPublish ? undefined : t('Your role can save drafts; an editor publishes them.')"
                :error="form.errors.status"
            >
                <USelect v-model="form.status" :items="statuses" class="w-48" :disabled="!canPublish" />
            </UFormField>

            <UFormField
                v-if="form.status === 'published' && canPublish"
                :label="t('Publish at')"
                name="published_at"
                :help="
                    scheduled
                        ? t('Scheduled: the page stays hidden until then.')
                        : t('Leave empty to publish now, or pick a later time to schedule it.')
                "
                :error="form.errors.published_at"
            >
                <UInput v-model="form.published_at" type="datetime-local" class="w-64" />
            </UFormField>

            <SeoFields :form="form" :image="seoImage" />

            <ContentChecks
                ref="checksPanel"
                v-model:problems="problems"
                :form="form"
                :blocking="blockPublishingWithErrors"
            />

            <div class="flex gap-2">
                <UButton type="submit" :label="t('Save')" :loading="form.processing" :disabled="!lockHeld" />
                <UButton :label="t('Back')" color="neutral" variant="outline" :to="base" />
            </div>
        </fieldset>
    </form>

    <ModulePanels v-if="entry && activeTab === 'original'" :page-id="entry.id" :panels="panels ?? {}" />

    <UCard v-if="entry && shownRevisions.length" class="mt-8 max-w-3xl">
        <template #header>
            <p class="font-medium text-highlighted">{{ t('Revisions') }}</p>
        </template>
        <ul class="divide-y divide-default">
            <li
                v-for="revision in shownRevisions"
                :key="revision.id"
                class="flex items-center justify-between gap-4 py-2 text-sm"
            >
                <div class="min-w-0">
                    <p class="truncate text-highlighted">{{ revision.title }}</p>
                    <p class="text-xs text-muted">
                        <LocalTime :value="revision.created_at" />
                    </p>
                </div>
                <UButton
                    :label="t('Restore')"
                    icon="i-lucide-history"
                    size="xs"
                    color="neutral"
                    variant="outline"
                    @click="restore(revision)"
                />
            </li>
        </ul>
    </UCard>
</template>
