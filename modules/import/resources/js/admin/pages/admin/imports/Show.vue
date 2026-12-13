<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue';
import { router } from '@inertiajs/vue3';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import type { ContentImport, ImportSummary } from '@/shared/types';

const props = defineProps<{ import: ContentImport }>();

const { t } = useI18n();
const summary = computed<ImportSummary | null>(() => (props.import.summary ? JSON.parse(props.import.summary) : null));
const running = computed(() => props.import.status === 'queued' || props.import.status === 'running');
const percent = computed(() =>
    props.import.total ? Math.round((props.import.processed / props.import.total) * 100) : 0,
);

// While it runs, ask for the import again every two seconds.
let timer: ReturnType<typeof setInterval> | undefined;
watch(
    running,
    (isRunning) => {
        clearInterval(timer);
        if (isRunning) timer = setInterval(() => router.reload({ only: ['import'] }), 2000);
    },
    { immediate: true },
);
onBeforeUnmount(() => clearInterval(timer));

const starting = ref(false);

function start(): void {
    router.post(
        `/admin/imports/${props.import.id}/run`,
        {},
        {
            onStart: () => (starting.value = true),
            onFinish: () => (starting.value = false),
        },
    );
}
</script>

<template>
    <PageMeta :title="t('Import :name', { name: props.import.file_name })" />
    <PageActions>
        <UButton
            :label="t('All imports')"
            icon="i-lucide-arrow-left"
            color="neutral"
            variant="outline"
            to="/admin/imports"
        />
    </PageActions>
    <UCard>
        <template #header>
            <p class="font-medium text-highlighted">
                {{ props.import.status === 'pending' ? t('What this import will do') : t('What this import did') }}
            </p>
            <p v-if="props.import.status === 'pending'" class="text-sm text-muted">
                {{ t('Nothing has changed yet. Images are downloaded when the import runs.') }}
            </p>
        </template>
        <dl v-if="summary" class="grid grid-cols-2 gap-3 text-sm sm:grid-cols-3">
            <div>
                <dt class="text-muted">{{ t('Pages') }}</dt>
                <dd class="text-xl font-semibold">{{ summary.pages }}</dd>
            </div>
            <div>
                <dt class="text-muted">{{ t('Posts') }}</dt>
                <dd class="text-xl font-semibold">{{ summary.posts }}</dd>
            </div>
            <div>
                <dt class="text-muted">{{ t('New') }}</dt>
                <dd class="text-xl font-semibold">{{ summary.created }}</dd>
            </div>
            <div>
                <dt class="text-muted">{{ t('Changed') }}</dt>
                <dd class="text-xl font-semibold">{{ summary.updated }}</dd>
            </div>
            <div>
                <dt class="text-muted">{{ t('Images') }}</dt>
                <dd class="text-xl font-semibold">{{ summary.images }}</dd>
            </div>
            <div>
                <dt class="text-muted">{{ t('Redirects') }}</dt>
                <dd class="text-xl font-semibold">{{ summary.redirects }}</dd>
            </div>
        </dl>
        <div v-if="running" class="mt-4">
            <UProgress :model-value="percent" />
            <p class="mt-1 text-sm text-muted">
                {{ t(':done of :total imported', { done: props.import.processed, total: props.import.total }) }}
            </p>
        </div>
        <UAlert
            v-if="props.import.error"
            class="mt-4"
            color="error"
            variant="subtle"
            :description="props.import.error"
        />
        <div v-if="summary?.problems.length" class="mt-4 text-sm">
            <p class="font-medium text-highlighted">{{ t("Images that couldn't be imported") }}</p>
            <ul class="list-disc ps-5 text-muted">
                <li v-for="problem in summary.problems" :key="problem">{{ problem }}</li>
            </ul>
        </div>
        <template v-if="props.import.status === 'pending'" #footer>
            <UButton icon="i-lucide-play" :label="t('Start the import')" :loading="starting" @click="start" />
        </template>
        <template v-else-if="props.import.status === 'finished'" #footer>
            <div class="flex flex-wrap gap-2">
                <UButton :label="t('See the pages')" icon="i-lucide-file-text" to="/admin/pages" />
                <UButton
                    v-if="summary?.images"
                    :label="t('See the images')"
                    icon="i-lucide-image"
                    color="neutral"
                    variant="outline"
                    to="/admin/media"
                />
            </div>
        </template>
    </UCard>
</template>
