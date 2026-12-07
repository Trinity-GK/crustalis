<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import type { TabsItem } from '@nuxt/ui';
import { computed, ref } from 'vue';
import PageTranslationForm from '@/admin/components/PageTranslationForm.vue';
import PendingChangePanel from '@/admin/components/PendingChangePanel.vue';
import AdminLayout from '@/admin/layouts/AdminLayout.vue';
import { useSiteUrl } from '@/admin/lib/site';
import { LANGUAGE_NAMES, useI18n } from '@/shared/i18n';
import type { CmsPage, PageRevision, PageStatus, PageTranslation, PendingChange } from '@/shared/types';

const props = defineProps<{
    page: CmsPage | null;
    revisions: PageRevision[];
    translations: PageTranslation[];
    changes?: PendingChange[];
    languages: { original: string; translations: string[] };
    canPublish: boolean;
}>();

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
});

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
    { label: languageName(props.languages.original), value: 'original', slot: 'original' as const },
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

function slugify(value: string): string {
    return value
        .normalize('NFKD')
        .replace(/[̀-ͯ]/g, '')
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-+|-+$/g, '');
}

function onTitleInput(): void {
    if (!slugTouched.value) {
        form.slug = slugify(form.title);
    }
}

function onTitleBlur(): void {
    form.validate({ only: slugTouched.value ? ['title'] : ['title', 'slug'] });
}

function translationFor(code: string): PageTranslation | null {
    return props.translations.find((translation) => translation.locale === code) ?? null;
}

function restore(revision: PageRevision): void {
    if (!props.page) return;
    // The restored text replaces the form's, so its state is rebuilt rather than kept...
    router.put(
        `/admin/pages/${props.page.id}/revisions/${revision.id}`,
        {},
        { preserveScroll: true, preserveState: false },
    );
}

function submit(): void {
    form.submit({ preserveScroll: true });
}
</script>

<template>
    <AdminLayout :title="page ? t('Edit: :title', { title: page.title }) : t('New page')">
        <template #actions>
            <UButton
                v-if="page"
                :label="t('View')"
                icon="i-lucide-eye"
                color="neutral"
                variant="outline"
                :to="siteUrl(`/pages/${page.slug}`)"
                target="_blank"
            />
        </template>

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
                    <UTextarea v-model="form.body" class="w-full font-mono" :rows="16" @blur="form.validate('body')" />
                </UFormField>

                <UFormField
                    :label="t('Status')"
                    name="status"
                    :help="canPublish ? undefined : t('Your role can save drafts; an editor publishes them.')"
                    :error="form.errors.status"
                >
                    <USelect v-model="form.status" :items="statuses" class="w-48" :disabled="!canPublish" />
                </UFormField>

                <div class="flex gap-2">
                    <UButton type="submit" :label="page ? t('Save') : t('Create page')" :loading="form.processing" />
                    <UButton :label="t('Back')" color="neutral" variant="outline" to="/admin/pages" />
                </div>
            </form>

            <UCard v-if="page && revisions.length" class="mt-8 max-w-3xl">
                <template #header>
                    <p class="font-medium text-highlighted">{{ t('Revisions') }}</p>
                    <p class="text-sm text-muted">
                        {{ t('Each save keeps the previous version. Restoring saves the current one first.') }}
                    </p>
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
                                {{ new Date(revision.created_at).toLocaleString(locale) }} ·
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
    </AdminLayout>
</template>
