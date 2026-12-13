<script setup lang="ts">
import { router, usePage } from '@inertiajs/vue3';
import { computed } from 'vue';
import { useI18n } from '@/shared/i18n';
import type { PendingChange } from '@/shared/types';
import LocalTime from '@/shared/components/LocalTime.vue';
import Placeholders from '@/shared/components/Placeholders.vue';

const props = defineProps<{
    change: PendingChange;
    live: { title: string; slug: string; excerpt: string | null; body: string } | null;
    canPublish: boolean;
}>();

const { t } = useI18n();
const page = usePage();

const isAuthor = computed(() => props.change.user_id === page.props.auth.user?.id);

// Only the fields that actually change are shown, current next to proposed.
const differences = computed(() =>
    (
        [
            ['title', t('Title')],
            ['slug', t('Slug')],
            ['excerpt', t('Excerpt')],
            ['body', t('Body')],
        ] as const
    )
        .map(([field, label]) => ({
            field,
            label,
            current: props.live?.[field] ?? '',
            proposed: props.change[field] ?? '',
        }))
        .filter((difference) => difference.current !== difference.proposed),
);

// Both change what the editor's form should start from, so its state is rebuilt from the new page
// rather than kept (keeping it would let the next Save overwrite what was just approved)...
function approve(): void {
    router.post(`/admin/page-changes/${props.change.id}/approval`, {}, { preserveScroll: true, preserveState: false });
}

function discard(): void {
    router.delete(`/admin/page-changes/${props.change.id}`, { preserveScroll: true, preserveState: false });
}
</script>

<template>
    <UCard class="mb-6 max-w-3xl" :ui="{ root: 'ring-info/40' }">
        <template #header>
            <div class="flex flex-wrap items-center justify-between gap-3">
                <div>
                    <p class="flex items-center gap-2 font-medium text-highlighted">
                        <UIcon name="i-lucide-clock" class="size-4 text-info" />
                        {{ t('Changes waiting for approval') }}
                    </p>
                    <p class="text-sm text-muted">
                        <Placeholders :text="t(':name · :date')">
                            <template #name>{{ change.authorName ?? t('Unknown') }}</template>
                            <template #date><LocalTime :value="change.updated_at" /></template>
                        </Placeholders>
                    </p>
                </div>
                <div class="flex gap-2">
                    <UButton
                        v-if="canPublish"
                        :label="t('Approve and publish')"
                        icon="i-lucide-check"
                        color="success"
                        @click="approve"
                    />
                    <UButton
                        v-if="canPublish || isAuthor"
                        :label="isAuthor ? t('Withdraw') : t('Reject')"
                        icon="i-lucide-x"
                        color="neutral"
                        variant="outline"
                        @click="discard"
                    />
                </div>
            </div>
        </template>

        <UAlert
            v-if="page.props.errors.slug && canPublish"
            color="error"
            variant="subtle"
            class="mb-4"
            :title="page.props.errors.slug"
        />

        <p v-if="!canPublish" class="mb-4 text-sm text-muted">
            {{
                t(
                    'The live page keeps its current content until someone with publishing rights approves these changes. Saving again replaces them.',
                )
            }}
        </p>

        <dl v-if="differences.length" class="space-y-4 text-sm">
            <div v-for="difference in differences" :key="difference.field">
                <dt class="mb-1 font-medium">{{ difference.label }}</dt>
                <dd class="grid gap-2 sm:grid-cols-2">
                    <div class="rounded-md bg-error/5 p-2">
                        <p class="mb-1 text-xs text-muted">{{ t('Live') }}</p>
                        <pre class="max-h-64 overflow-auto font-sans whitespace-pre-wrap">{{
                            difference.current || '—'
                        }}</pre>
                    </div>
                    <div class="rounded-md bg-success/5 p-2">
                        <p class="mb-1 text-xs text-muted">{{ t('Proposed') }}</p>
                        <pre class="max-h-64 overflow-auto font-sans whitespace-pre-wrap">{{
                            difference.proposed || '—'
                        }}</pre>
                    </div>
                </dd>
            </div>
        </dl>
        <p v-else class="text-sm text-muted">{{ t('No differences from the live page.') }}</p>
    </UCard>
</template>
