<script setup lang="ts">
// Shareable preview links for a page's draft: anyone with the link sees the current draft until it
// expires or is revoked. The link itself is shown once, right after it's made (only a hash is kept).
import { router, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import { useI18n } from '@/shared/i18n';
import type { PreviewLink } from '@/shared/types';
import LocalTime from '@/shared/components/LocalTime.vue';
import Placeholders from '@/shared/components/Placeholders.vue';

// From the module's `editor_panel` (modules/previews/src/lib.rs).
const props = defineProps<{ pageId: number; data: { previews: PreviewLink[] } }>();

const { t } = useI18n();
const page = usePage();

const days = ref(7);
const lifetimes = computed(() => [
    { label: t('1 day'), value: 1 },
    { label: t('7 days'), value: 7 },
    { label: t('30 days'), value: 30 },
]);
const created = computed(() => {
    const link = (page.flash as Record<string, unknown> | undefined)?.previewLink;
    return typeof link === 'string' ? link : null;
});
const copied = ref(false);

function create(): void {
    router.post(`/admin/pages/${props.pageId}/previews`, { days: days.value }, { preserveScroll: true });
}

function revoke(id: number): void {
    router.delete(`/admin/pages/${props.pageId}/previews/${id}`, { preserveScroll: true });
}

async function copy(link: string): Promise<void> {
    await navigator.clipboard.writeText(link);
    copied.value = true;
}
</script>

<template>
    <UCard class="mt-8 max-w-3xl">
        <template #header>
            <p class="font-medium text-highlighted">{{ t('Preview links') }}</p>
            <p class="text-sm text-muted">
                {{
                    t(
                        'Anyone with a link sees the current draft, without an account, until it expires or you revoke it.',
                    )
                }}
            </p>
        </template>

        <div class="flex flex-wrap items-center gap-2">
            <USelect v-model="days" :items="lifetimes" class="w-32" :aria-label="t('Expires after')" />
            <UButton :label="t('Create preview link')" icon="i-lucide-link" @click="create" />
        </div>

        <div v-if="created" class="mt-4 flex items-center gap-2">
            <UInput :model-value="created" readonly class="flex-1" />
            <UButton
                :label="copied ? t('Copied') : t('Copy')"
                color="neutral"
                variant="outline"
                @click="copy(created)"
            />
        </div>
        <p v-if="created" class="mt-1 text-xs text-muted">{{ t('Copy it now: it is not shown again.') }}</p>

        <ul v-if="data.previews.length" class="mt-4 divide-y divide-default text-sm">
            <li v-for="preview in data.previews" :key="preview.id" class="flex items-center justify-between gap-3 py-2">
                <span>
                    <Placeholders :text="t('By :name on :date')">
                        <template #name>{{ preview.createdBy ?? t('Unknown') }}</template>
                        <template #date><LocalTime :value="preview.createdAt" /></template>
                    </Placeholders>
                    ·
                    <Placeholders :text="t('Expires :date')">
                        <template #date><LocalTime :value="preview.expiresAt" /></template>
                    </Placeholders>
                </span>
                <UButton :label="t('Revoke')" color="error" variant="ghost" size="sm" @click="revoke(preview.id)" />
            </li>
        </ul>
    </UCard>
</template>
