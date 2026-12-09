<script setup lang="ts">
import EditLock from '@/admin/components/EditLock.vue';
import ContentChecks from '@/admin/components/ContentChecks.vue';
import SeoFields from '@/admin/components/SeoFields.vue';
import PreviewLinks from '@/admin/components/PreviewLinks.vue';
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { router, useForm } from '@inertiajs/vue3';
import { computed, ref, useTemplateRef } from 'vue';
import MarkdownEditor from '@/admin/components/MarkdownEditor.vue';
import { useSiteUrl } from '@/admin/lib/site';
import { useI18n } from '@/shared/i18n';
import type { CmsPage, ContentType, LockClaim, PageRevision, PageStatus, PreviewLink, Problem } from '@/shared/types';

const props = defineProps<{
    contentType: ContentType;
    entry: CmsPage | null;
    values: Record<string, string>;
    revisions: PageRevision[];
    tags: string[];
    canPublish: boolean;
    seoImage: string | null;
    previews?: PreviewLink[];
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
    fields: Object.fromEntries(props.contentType.fields.map((field) => [field.key, props.values[field.key] ?? ''])),
});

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

function slugify(value: string): string {
    return value
        .normalize('NFKD')
        .replace(/[̀-ͯ]/g, '')
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-+|-+$/g, '');
}

function onTitleInput(): void {
    if (!slugTouched.value) form.slug = slugify(form.title);
}

function fieldError(key: string): string | undefined {
    return (form.errors as Record<string, string | undefined>)[`fields.${key}`];
}

function restore(revision: PageRevision): void {
    if (!props.entry) return;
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

function submit(): void {
    const save = () =>
        form
            .transform((data) => ({
                ...data,
                published_at: toUtc(data.published_at),
                version: props.entry?.updated_at ?? null,
            }))
            .submit({ preserveScroll: true });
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
            :label="t('Translations')"
            icon="i-lucide-languages"
            color="neutral"
            variant="outline"
            :to="`/admin/pages/${entry.id}/edit`"
        />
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

    <form class="max-w-3xl space-y-5" @submit.prevent="submit">
        <fieldset :disabled="readOnly" class="min-w-0 space-y-5">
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
                    @blur="form.validate({ only: slugTouched ? ['title'] : ['title', 'slug'] })"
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

            <UFormField
                v-for="field in contentType.fields"
                :key="field.key"
                :label="t(field.label)"
                :name="`fields.${field.key}`"
                :required="field.required"
                :hint="field.required ? undefined : t('Optional')"
                :error="fieldError(field.key)"
            >
                <UInput v-if="field.kind === 'date'" v-model="form.fields[field.key]" type="date" class="w-48" />
                <UInput
                    v-else
                    v-model="form.fields[field.key]"
                    class="w-full"
                    :maxlength="typeof field.kind === 'object' ? field.kind.text.max : undefined"
                />
            </UFormField>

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

    <PreviewLinks v-if="entry" :page-id="entry.id" :previews="previews ?? []" />

    <UCard v-if="entry && revisions.length" class="mt-8 max-w-3xl">
        <template #header>
            <p class="font-medium text-highlighted">{{ t('Revisions') }}</p>
        </template>
        <ul class="divide-y divide-default">
            <li
                v-for="revision in revisions"
                :key="revision.id"
                class="flex items-center justify-between gap-4 py-2 text-sm"
            >
                <div class="min-w-0">
                    <p class="truncate text-highlighted">{{ revision.title }}</p>
                    <p class="text-xs text-muted">
                        {{ new Date(revision.created_at).toLocaleString(locale) }}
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
