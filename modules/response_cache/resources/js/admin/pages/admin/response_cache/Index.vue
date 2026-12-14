<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import LocalTime from '@/shared/components/LocalTime.vue';
import Placeholders from '@/shared/components/Placeholders.vue';
import { useI18n } from '@/shared/i18n';
import type { ResponseCacheChange, ResponseCacheRules, ResponseCacheStats } from '@/shared/types';

// Server side: modules/response_cache/src/admin.rs.
const props = defineProps<{
    rules: ResponseCacheRules;
    offered: string[];
    stats: ResponseCacheStats | null;
    lastChange: ResponseCacheChange | null;
}>();

const { t } = useI18n();

const form = useForm('put', '/admin/response-cache', {
    on: props.rules.on,
    // Sent from `offered` and `others` (see `save`); here for its validation error.
    routes: props.rules.routes,
    offered: props.rules.routes.filter((route) => props.offered.includes(route)),
    others: props.rules.routes.filter((route) => !props.offered.includes(route)).join('\n'),
    lifetime: props.rules.lifetime,
    max_pages: props.rules.max_pages,
    parameters: props.rules.parameters.join('\n'),
});

const lines = (text: string): string[] =>
    text
        .split('\n')
        .map((line) => line.trim())
        .filter((line) => line !== '');

function save(): void {
    form.transform((data) => ({
        on: data.on,
        routes: [...data.offered, ...lines(data.others)],
        lifetime: data.lifetime,
        max_pages: data.max_pages,
        parameters: lines(data.parameters),
    })).submit({ preserveScroll: true });
}

useUnsavedChanges(form);

const routeItems = computed(() => props.offered.map((route) => ({ label: route, value: route })));

const answered = computed(() => (props.stats ? props.stats.hits + props.stats.misses : 0));
const hitRate = computed(() =>
    props.stats && answered.value > 0 ? Math.round((props.stats.hits / answered.value) * 100) : null,
);

const emptyOpen = ref(false);
const emptying = ref(false);

function empty(): void {
    router.delete('/admin/response-cache', {
        preserveScroll: true,
        onStart: () => (emptying.value = true),
        onFinish: () => {
            emptying.value = false;
            emptyOpen.value = false;
        },
    });
}
</script>

<template>
    <PageMeta :title="t('Response cache')" />
    <PageActions>
        <UModal
            v-model:open="emptyOpen"
            :title="t('Empty the cache?')"
            :description="t('Every page of this site is built afresh on its next visit. Nothing else changes.')"
        >
            <UButton :label="t('Empty the cache')" icon="i-lucide-eraser" color="neutral" variant="outline" />

            <template #footer>
                <div class="flex w-full justify-end gap-2">
                    <UButton :label="t('Cancel')" color="neutral" variant="outline" @click="emptyOpen = false" />
                    <UButton :label="t('Empty the cache')" :loading="emptying" @click="empty" />
                </div>
            </template>
        </UModal>
    </PageActions>

    <p class="mb-6 max-w-3xl text-sm text-muted">
        {{
            t(
                'Visitors who aren’t signed in get these pages from a cache instead of having them built again. A page stays cached until anything it may show changes: a save anywhere in the admin, a comment or a scheduled post going live empties the cache at once.',
            )
        }}
    </p>

    <div v-if="stats" class="mb-6 grid max-w-3xl gap-3 sm:grid-cols-3">
        <UCard>
            <p class="text-sm text-muted">{{ t('Served from the cache') }}</p>
            <p class="text-2xl font-semibold tabular-nums">{{ stats.hits.toLocaleString() }}</p>
            <p v-if="hitRate !== null" class="text-sm text-muted">
                {{ t(':percent% of cacheable visits', { percent: hitRate }) }}
            </p>
        </UCard>
        <UCard>
            <p class="text-sm text-muted">{{ t('Built and cached') }}</p>
            <p class="text-2xl font-semibold tabular-nums">{{ stats.stored.toLocaleString() }}</p>
            <p class="text-sm text-muted">
                {{ t(':count built in all', { count: stats.misses.toLocaleString() }) }}
            </p>
        </UCard>
        <UCard>
            <p class="text-sm text-muted">{{ t('Last change') }}</p>
            <p v-if="lastChange" class="font-medium">
                <code v-if="lastChange.table">{{ lastChange.table }}</code>
                <span v-else>{{ t('The database’s structure') }}</span>
            </p>
            <p v-if="lastChange" class="text-sm text-muted"><LocalTime :value="lastChange.at" /></p>
            <p v-else class="text-sm text-muted">{{ t('None counted yet.') }}</p>
        </UCard>
        <p v-if="stats.since" class="text-sm text-muted sm:col-span-3">
            <Placeholders :text="t('Counted on every server since :when, up to the last few seconds.')">
                <template #when><LocalTime :value="stats.since" /></template>
            </Placeholders>
        </p>
    </div>

    <form class="max-w-3xl space-y-5" @submit.prevent="save">
        <UFormField name="on" :error="form.errors.on">
            <USwitch v-model="form.on" :label="t('Cache pages for visitors')" />
        </UFormField>

        <UFormField
            :label="t('Pages to cache')"
            name="routes"
            :help="t('The modules’ public pages that show only stored content.')"
            :error="form.errors.routes"
        >
            <UCheckboxGroup v-if="routeItems.length" v-model="form.offered" :items="routeItems" class="font-mono" />
            <p v-else class="text-sm text-muted">{{ t('No module offers pages to cache.') }}</p>
        </UFormField>

        <UFormField
            :label="t('Other routes')"
            name="others"
            :help="
                t(
                    'One route per line, as it’s registered: /events or /products/{slug}. Only add pages that look the same to every visitor and change only when stored data does.',
                )
            "
        >
            <UTextarea v-model="form.others" class="w-full font-mono" :rows="3" placeholder="/events" />
        </UFormField>

        <div class="flex flex-wrap items-start gap-3">
            <UFormField
                :label="t('Longest time cached (minutes)')"
                name="lifetime"
                :help="t('Even when nothing changes, for pages that also depend on the time.')"
                :error="form.errors.lifetime"
            >
                <UInputNumber v-model="form.lifetime" :min="1" :max="10080" class="w-40" />
            </UFormField>
            <UFormField
                :label="t('Most pages kept')"
                name="max_pages"
                :help="t('Pages past this are built for each visit until the next change.')"
                :error="form.errors.max_pages"
            >
                <UInputNumber v-model="form.max_pages" :min="10" :max="100000" class="w-40" />
            </UFormField>
        </div>

        <UFormField
            :label="t('Query parameters allowed')"
            name="parameters"
            :help="
                t(
                    'One per line, like page for /blog?page=2. An address with any other parameter (a tracking code, a preview link) is never cached.',
                )
            "
            :error="form.errors.parameters"
        >
            <UTextarea v-model="form.parameters" class="w-full font-mono" :rows="2" />
        </UFormField>

        <UButton type="submit" :label="t('Save')" :loading="form.processing" />
    </form>
</template>
