<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { ref } from 'vue';
import AdminLayout from '@/admin/layouts/AdminLayout.vue';
import { useSiteUrl } from '@/admin/lib/site';
import type { CmsPage, PageStatus } from '@/shared/types';

const props = defineProps<{ page: CmsPage | null }>();

const siteUrl = useSiteUrl();

// Precognition: the same Rust rules that guard the save run live as fields lose focus.
const form = useForm(props.page ? 'put' : 'post', props.page ? `/admin/pages/${props.page.id}` : '/admin/pages', {
    title: props.page?.title ?? '',
    slug: props.page?.slug ?? '',
    excerpt: props.page?.excerpt ?? '',
    body: props.page?.body ?? '',
    status: (props.page?.status ?? 'draft') as PageStatus,
});

const statuses = [
    { label: 'Draft', value: 'draft' },
    { label: 'Published', value: 'published' },
];

const bodyHelp =
    'Markdown: **bold**, _italic_, ## headings, - lists, [links](https://…) and tables. Raw HTML is stripped.';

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

function submit(): void {
    form.submit({ preserveScroll: true });
}
</script>

<template>
    <AdminLayout :title="page ? `Edit: ${page.title}` : 'New page'">
        <template #actions>
            <UButton
                v-if="page"
                label="View"
                icon="i-lucide-eye"
                color="neutral"
                variant="outline"
                :to="siteUrl(`/pages/${page.slug}`)"
                target="_blank"
            />
        </template>

        <form class="max-w-3xl space-y-5" @submit.prevent="submit">
            <UFormField label="Title" name="title" required :error="form.errors.title">
                <UInput
                    v-model="form.title"
                    class="w-full"
                    maxlength="255"
                    @update:model-value="onTitleInput"
                    @blur="onTitleBlur"
                />
            </UFormField>

            <UFormField
                label="Slug"
                name="slug"
                required
                help="Lowercase letters, numbers and dashes."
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

            <UFormField label="Excerpt" name="excerpt" hint="Optional" :error="form.errors.excerpt">
                <UTextarea
                    v-model="form.excerpt"
                    class="w-full"
                    :rows="2"
                    maxlength="500"
                    @blur="form.validate('excerpt')"
                />
            </UFormField>

            <UFormField label="Body" name="body" required :help="bodyHelp" :error="form.errors.body">
                <UTextarea v-model="form.body" class="w-full font-mono" :rows="16" @blur="form.validate('body')" />
            </UFormField>

            <UFormField label="Status" name="status" :error="form.errors.status">
                <USelect v-model="form.status" :items="statuses" class="w-48" />
            </UFormField>

            <div class="flex gap-2">
                <UButton type="submit" :label="page ? 'Save' : 'Create page'" :loading="form.processing" />
                <UButton label="Back" color="neutral" variant="outline" to="/admin/pages" />
            </div>
        </form>
    </AdminLayout>
</template>
