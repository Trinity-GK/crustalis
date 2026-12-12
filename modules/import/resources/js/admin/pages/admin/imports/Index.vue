<script setup lang="ts">
import { computed } from 'vue';
import { useForm } from '@inertiajs/vue3';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import type { ContentImport } from '@/shared/types';
import LocalTime from '@/shared/components/LocalTime.vue';

const props = defineProps<{
    imports: ContentImport[];
    authors: { id: number; name: string; email: string }[];
    maxMegabytes: number;
}>();

const { t } = useI18n();
const form = useForm({ file: null as File | null, fallback_author_id: undefined as number | undefined });
const authorItems = computed(() =>
    props.authors.map((author) => ({ label: `${author.name} (${author.email})`, value: author.id })),
);

function submit(): void {
    form.post('/admin/imports', { forceFormData: true });
}

function statusLabel(status: string): string {
    return (
        {
            pending: t('Waiting to start'),
            queued: t('Queued'),
            running: t('Running'),
            finished: t('Finished'),
            failed: t('Failed'),
        }[status] ?? status
    );
}
</script>

<template>
    <PageMeta :title="t('Import')" />
    <p class="mb-4 text-sm text-muted">
        {{
            t(
                'Bring pages and posts over from WordPress (Tools → Export, all content) or from Markdown files with front matter. You see what will happen before anything changes, and importing the same file again updates what it made.',
            )
        }}
    </p>
    <UCard class="mb-6">
        <form class="space-y-4" @submit.prevent="submit">
            <UFormField :error="form.errors.file">
                <UFileUpload
                    v-model="form.file"
                    layout="list"
                    :file-image="false"
                    accept=".xml,.zip"
                    icon="i-lucide-file-up"
                    :label="t('Drop a file here or click to choose')"
                    :description="
                        t('A WordPress export (.xml) or a zip of Markdown files (.zip), up to :size MB.', {
                            size: maxMegabytes,
                        })
                    "
                    class="w-full"
                />
            </UFormField>
            <UFormField
                v-if="authors.length"
                :label="t('Author for unmatched content')"
                :description="t('Authors are matched to users by email; anything else is credited to this user.')"
                :error="form.errors.fallback_author_id"
            >
                <USelect
                    v-model="form.fallback_author_id"
                    :items="authorItems"
                    :placeholder="t('No author')"
                    class="w-full sm:w-96"
                />
            </UFormField>
            <UButton type="submit" :loading="form.processing" :disabled="!form.file" :label="t('Read the file')" />
        </form>
    </UCard>

    <UCard v-if="imports.length">
        <template #header>
            <p class="font-medium text-highlighted">{{ t('Recent imports') }}</p>
        </template>
        <ul class="divide-y divide-default">
            <li v-for="item in imports" :key="item.id" class="flex items-center gap-3 py-2 text-sm">
                <ULink :to="`/admin/imports/${item.id}`" class="font-medium text-highlighted">{{
                    item.file_name
                }}</ULink>
                <UBadge
                    variant="subtle"
                    :color="item.status === 'failed' ? 'error' : item.status === 'finished' ? 'success' : 'neutral'"
                >
                    {{ statusLabel(item.status) }}
                </UBadge>
                <LocalTime :value="item.created_at" class="ms-auto text-muted" />
            </li>
        </ul>
    </UCard>
</template>
