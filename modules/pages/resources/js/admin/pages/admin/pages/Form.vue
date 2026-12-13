<script setup lang="ts">
import EditLock from '@modules/pages/resources/js/admin/components/EditLock.vue';
import ContentChecks from '@modules/pages/resources/js/admin/components/ContentChecks.vue';
import SeoFields from '@modules/pages/resources/js/admin/components/SeoFields.vue';
import ModulePanels from '@modules/pages/resources/js/admin/components/ModulePanels.vue';
import { confirmDiscardingChanges, useUnsavedChanges } from '@/admin/lib/unsaved';
import PageActions from '@/admin/components/PageActions.vue';
import ModuleFields from '@/admin/components/ModuleFields.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { router, useForm, usePage } from '@inertiajs/vue3';
import type { TabsItem } from '@nuxt/ui';
import { computed, defineAsyncComponent, provide, ref, shallowRef, useTemplateRef } from 'vue';
import { sessions } from 'virtual:cms-modules/admin';
import { editorForm } from '@modules/pages/resources/js/admin/lib/editor-form';
import type { SharedEditing } from '@modules/pages/resources/js/admin/lib/shared-editing';
import EditorPresence from '@modules/pages/resources/js/admin/components/EditorPresence.vue';
import MarkdownEditor from '@modules/pages/resources/js/admin/components/MarkdownEditor.vue';
import PageTranslationForm from '@modules/pages/resources/js/admin/components/PageTranslationForm.vue';
import PendingChangePanel from '@modules/pages/resources/js/admin/components/PendingChangePanel.vue';
import { useSiteUrl } from '@/admin/lib/site';
import { LANGUAGE_NAMES, useI18n } from '@/shared/i18n';
import { useSlugSuggestion } from '@modules/pages/resources/js/admin/lib/slug-suggestion';
import { route } from '@/shared/routes';
import LocalTime from '@/shared/components/LocalTime.vue';
import type {
    CmsPage,
    PageFieldSection,
    PageRevision,
    PageStatus,
    PageTranslation,
    PendingChange,
    LockClaim,
    Problem,
} from '@/shared/types';

const props = defineProps<{
    page: CmsPage | null;
    revisions: PageRevision[];
    /** Each translation's own revisions, newest first; `locale` says whose. */
    translationRevisions?: PageRevision[];
    translations: PageTranslation[];
    changes?: PendingChange[];
    languages: { original: string; translations: string[] };
    parents: { id: number; title: string; path: string }[];
    tags: string[];
    fieldSections: PageFieldSection[];
    fieldValues: Record<string, Record<string, string | number | boolean | null>>;
    canPublish: boolean;
    seoImage: string | null;
    panels?: Record<string, unknown>;
    lock?: LockClaim | null;
    /** How to join the session in which several people edit this page, from the module that shares it. */
    session?: { module: string; data: unknown } | null;
    checks: Problem[];
    blockPublishingWithErrors: boolean;
}>();

// Whether this editor holds the page's lock and may save (always, for a new item), and whether the
// form is read-only because someone else is editing.
const lockHeld = ref(true);
const readOnly = ref(false);

// A page several people edit at once: the module's component joins the session, then binds the
// form and the body to the shared document. If the body can't be shared, the page uses its lock.
const sessionLoader = props.session ? sessions[props.session.module] : undefined;
const sessionComponent = sessionLoader ? defineAsyncComponent(sessionLoader) : null;
const sessionMode = ref<'joining' | 'shared' | 'lock'>(sessionComponent ? 'joining' : 'lock');
const shared = shallowRef<SharedEditing | null>(null);

function onShared(binding: SharedEditing): void {
    shared.value = binding;
    sessionMode.value = 'shared';
}

function onLockFallback(): void {
    shared.value = null;
    sessionMode.value = 'lock';
}

const { t, locale } = useI18n();
const siteUrl = useSiteUrl();

function changeFor(code: string): PendingChange | null {
    return props.changes?.find((change) => change.locale === code) ?? null;
}

// Someone without publishing rights keeps working on their waiting changes, not the live text.
const startFrom = !props.canPublish ? (changeFor('') ?? props.page) : props.page;

// Precognition: the same Rust rules that guard the save run live as fields lose focus.
const form = useForm(props.page ? 'put' : 'post', props.page ? `/admin/pages/${props.page.id}` : '/admin/pages', {
    title: startFrom?.title ?? '',
    slug: startFrom?.slug ?? '',
    excerpt: startFrom?.excerpt ?? '',
    body: startFrom?.body ?? '',
    status: (props.page?.status ?? 'draft') as PageStatus,
    published_at: toLocalInput(props.page?.published_at ?? null),
    seo_title: props.page?.seo_title ?? '',
    seo_description: props.page?.seo_description ?? '',
    seo_image_id: props.page?.seo_image_id ?? null,
    noindex: props.page?.noindex ?? false,
    parent_id: props.page?.parent_id ?? 0,
    tags: [...props.tags],
    // Module page fields, `{ module: { key: value } }` (PageHooks::page_fields in Rust).
    fields: Object.fromEntries(
        Object.entries(props.fieldValues).map(([module, values]) => [module, { ...values }]),
    ) as Record<string, Record<string, string | number | boolean | null>>,
});
provide(editorForm, form);

// The page itself and the pages below it can't become its parent. `0` stands for none: a select
// item can't hold null.
const parentOptions = computed(() => [
    { label: t('None (top level)'), value: 0 },
    ...props.parents
        .filter(
            (candidate) =>
                !props.page || (candidate.id !== props.page.id && !candidate.path.startsWith(`${props.page.path}/`)),
        )
        .map((candidate) => ({
            label: `${candidate.title} — /pages/${candidate.path}`,
            value: candidate.id,
        })),
]);

// `datetime-local` shows and edits the time in the editor's own zone; the server gets UTC.
function toLocalInput(value: string | null): string {
    if (!value) return '';
    const date = new Date(value);
    return new Date(date.getTime() - date.getTimezoneOffset() * 60_000).toISOString().slice(0, 16);
}

function toUtc(value: string): string | null {
    return value ? new Date(value).toISOString().replace(/\.\d{3}Z$/, 'Z') : null;
}

const parentHelp = computed(() => t("Its address goes under the parent's, like /pages/about/team."));

const scheduled = computed(
    () => form.status === 'published' && form.published_at !== '' && new Date(form.published_at) > new Date(),
);

const statuses = computed(() => [
    { label: t('Draft'), value: 'draft' },
    { label: t('Published'), value: 'published' },
]);

function languageName(code: string): string {
    return LANGUAGE_NAMES[code] ?? code;
}

// The original first, then one tab per language the page can be translated into. A new page has to
// be saved before it can be translated.
const tabs = computed<TabsItem[]>(() => [
    {
        label: languageName(props.languages.original),
        value: 'original',
        slot: 'original' as const,
    },
    ...(props.page
        ? props.languages.translations.map((code) => ({
              label: languageName(code),
              value: code,
              slot: 'translation' as const,
              icon: props.translations.some((translation) => translation.locale === code)
                  ? 'i-lucide-check'
                  : 'i-lucide-plus',
          }))
        : []),
]);

const activeTab = ref('original');

const bodyHelp = computed(() =>
    t('Markdown: **bold**, _italic_, ## headings, - lists, [links](https://…) and tables. Raw HTML is stripped.'),
);

const slugTouched = ref(props.page !== null);

const slugs = useSlugSuggestion('page', (slug) => {
    if (!slugTouched.value) form.slug = slug;
});

function onTitleInput(): void {
    if (!slugTouched.value) {
        slugs.suggest(form.title);
    }
}

async function onTitleBlur(): Promise<void> {
    await slugs.settled();
    form.validate({ only: slugTouched.value ? ['title'] : ['title', 'slug'] });
}

function translationFor(code: string): PageTranslation | null {
    return props.translations.find((translation) => translation.locale === code) ?? null;
}

// The open tab's history: the original's, or that translation's.
const shownRevisions = computed(() =>
    activeTab.value === 'original'
        ? props.revisions
        : (props.translationRevisions ?? []).filter((revision) => revision.locale === activeTab.value),
);

function restore(revision: PageRevision): void {
    if (!props.page || !confirmDiscardingChanges()) return;
    // The restored text replaces the form's, so its state is rebuilt rather than kept...
    router.put(
        `/admin/pages/${props.page.id}/revisions/${revision.id}`,
        {},
        { preserveScroll: true, preserveState: false },
    );
}

const may = (permission: string) => usePage().props.auth.permissions.includes(permission);

// The copy is made from the saved page, so unsaved edits would be missing from it: save first.
function duplicate(): void {
    if (props.page) router.post(route('pages.admin.page_copies.store', { page: props.page.id }));
}

// Errors about the save itself rather than a field: someone else holds the lock or saved first.
const saveConflict = computed(() => {
    const errors = form.errors as Record<string, string | undefined>;
    return errors.version ?? errors.lock ?? errors.session;
});

const problems = ref<Problem[]>(props.checks);
const checksPanel = useTemplateRef<InstanceType<typeof ContentChecks>>('checksPanel');

async function submit(): Promise<void> {
    await slugs.settled();
    const save = () =>
        form
            .transform((data) => ({
                ...data,
                published_at: toUtc(data.published_at),
                parent_id: data.parent_id || null,
                version: props.page?.updated_at ?? null,
                ...shared.value?.saveData(),
            }))
            .submit({
                preserveScroll: true,
                // A new page opens in its editor, the same component: it starts from the saved page.
                // A shared page keeps its editor, bound to the document, and everyone keeps typing.
                ...(shared.value ? { preserveState: true } : props.page ? {} : { preserveState: 'errors' as const }),
            });
    if (checksPanel.value) checksPanel.value.guard(form.status === 'published', save);
    else save();
}

// A shared page keeps unsaved work in its session, so leaving loses nothing.
useUnsavedChanges(() => sessionMode.value !== 'shared' && form.isDirty);
</script>

<template>
    <PageMeta :title="page ? t('Edit: :title', { title: page.title }) : t('New page')" />
    <PageActions>
        <UButton
            v-if="page && may('pages.create')"
            :label="t('Duplicate')"
            icon="i-lucide-copy"
            color="neutral"
            variant="outline"
            :disabled="form.isDirty"
            :title="form.isDirty ? t('Save your changes first.') : undefined"
            @click="duplicate"
        />
        <UButton
            v-if="page"
            :label="t('View')"
            icon="i-lucide-eye"
            color="neutral"
            variant="outline"
            :to="siteUrl(`/pages/${page.path || page.slug}`)"
            target="_blank"
        />
    </PageActions>

    <EditorPresence v-if="page" :page-id="page.id" :shared="sessionMode !== 'lock'" />
    <component
        :is="sessionComponent"
        v-if="page && session && sessionComponent && sessionMode !== 'lock'"
        :page="page"
        :data="session.data"
        @ready="onShared"
        @fallback="onLockFallback"
        @save="submit"
    />
    <EditLock
        v-if="page && sessionMode === 'lock' && (lock || session)"
        v-model:held="lockHeld"
        v-model:read-only="readOnly"
        :page-id="page.id"
        :lock="lock"
    />

    <UTabs
        v-model="activeTab"
        :items="tabs"
        variant="link"
        :content="false"
        class="mb-6 max-w-3xl"
        :class="tabs.length === 1 ? 'hidden' : ''"
    />

    <PendingChangePanel
        v-if="page && changeFor(activeTab === 'original' ? '' : activeTab)"
        :key="`change-${activeTab}`"
        :change="changeFor(activeTab === 'original' ? '' : activeTab)!"
        :live="activeTab === 'original' ? page : translationFor(activeTab)"
        :can-publish="canPublish"
    />

    <div v-if="activeTab !== 'original'" class="max-w-3xl">
        <PageTranslationForm
            v-if="page"
            :key="activeTab"
            :page="page"
            :locale="activeTab"
            :translation="translationFor(activeTab)"
            :change="canPublish ? null : changeFor(activeTab)"
        />
    </div>

    <template v-else>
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
                        :ui="{ base: 'ps-16' }"
                        @update:model-value="slugTouched = true"
                        @blur="form.validate('slug')"
                    >
                        <template #leading><span class="text-sm text-muted">/pages/</span></template>
                    </UInput>
                </UFormField>

                <UFormField :label="t('Excerpt')" name="excerpt" :hint="t('Optional')" :error="form.errors.excerpt">
                    <UTextarea
                        v-model="form.excerpt"
                        class="w-full"
                        :rows="2"
                        maxlength="500"
                        @blur="form.validate('excerpt')"
                    />
                </UFormField>

                <UFormField :label="t('Body')" name="body" required :help="bodyHelp" :error="form.errors.body">
                    <MarkdownEditor
                        v-if="sessionMode !== 'joining'"
                        :key="sessionMode"
                        v-model="form.body"
                        :collaboration="shared?.extensions"
                        @blur="form.validate('body')"
                    />
                    <USkeleton v-else class="h-72 w-full" />
                </UFormField>

                <UFormField
                    :label="t('Parent page')"
                    name="parent_id"
                    :help="parentHelp"
                    :error="form.errors.parent_id"
                >
                    <USelect v-model="form.parent_id" :items="parentOptions" class="w-full max-w-md" />
                </UFormField>

                <UFormField
                    :label="t('Tags')"
                    name="tags"
                    :help="t('Up to 10. Each tag gets a page listing its pages, and a feed.')"
                    :error="form.errors.tags"
                >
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

                <section
                    v-for="section in fieldSections"
                    :key="section.module"
                    class="space-y-5 border-t border-default pt-5"
                >
                    <h2 class="font-semibold">{{ section.title }}</h2>
                    <ModuleFields
                        v-model="form.fields[section.module]!"
                        :fields="section.fields"
                        :prefix="`fields.${section.module}`"
                        :errors="form.errors as Record<string, string | undefined>"
                    />
                </section>

                <div class="flex gap-2">
                    <UButton
                        type="submit"
                        :label="page ? t('Save') : t('Create page')"
                        :loading="form.processing"
                        :disabled="!lockHeld || sessionMode === 'joining'"
                    />
                    <UButton :label="t('Back')" color="neutral" variant="outline" to="/admin/pages" />
                </div>
            </fieldset>
        </form>

        <ModulePanels v-if="page" :page-id="page.id" :panels="panels ?? {}" />
    </template>

    <UCard v-if="page && shownRevisions.length" class="mt-8 max-w-3xl">
        <template #header>
            <p class="font-medium text-highlighted">{{ t('Revisions') }}</p>
            <p class="text-sm text-muted">
                {{ t('Each save keeps the previous version. Restoring saves the current one first.') }}
            </p>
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
                        <LocalTime :value="revision.created_at" /> ·
                        {{ revision.status === 'published' ? t('Published') : t('Draft') }}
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
