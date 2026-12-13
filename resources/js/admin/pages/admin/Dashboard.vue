<script setup lang="ts">
import PageMeta from '@/admin/components/PageMeta.vue';
import { computed } from 'vue';
import ModuleCards from '@/admin/components/ModuleCards.vue';
import UpdateNotice from '@/admin/components/UpdateNotice.vue';
import type { Approval, AuditEntry, UpdateStatus } from '@/shared/types';
import { LANGUAGE_NAMES, useI18n } from '@/shared/i18n';
import { usePage } from '@inertiajs/vue3';
import LocalTime from '@/shared/components/LocalTime.vue';

const props = defineProps<{
    stats: { users: number; pages: number; published: number; media: number };
    activity: AuditEntry[];
    /** Where each activity row leads, by its id. */
    activityLinks: Record<number, string>;
    approvals: Approval[];
    /** Data for the cards installed modules add, by module name. */
    cards: Record<string, unknown>;
    /** A newer CMS release, for staff who manage the system; null otherwise. */
    update: UpdateStatus | null;
}>();

const { t, locale } = useI18n();
const can = computed(() => usePage().props.auth.can);
const mayViewPages = computed(() => usePage().props.auth.permissions.includes('pages.view'));

// Each tile opens its list, for those who may see it.
const tiles = computed(() => [
    {
        label: t('Users'),
        value: props.stats.users,
        icon: 'i-lucide-users',
        to: can.value.manageUsers ? '/admin/users' : undefined,
    },
    {
        label: t('Pages'),
        value: props.stats.pages,
        icon: 'i-lucide-file-text',
        to: mayViewPages.value ? '/admin/pages' : undefined,
    },
    {
        label: t('Published'),
        value: props.stats.published,
        icon: 'i-lucide-globe',
        to: mayViewPages.value ? '/admin/pages?status=published' : undefined,
    },
    {
        label: t('Images'),
        value: props.stats.media,
        icon: 'i-lucide-image',
        to: can.value.manageMedia ? '/admin/media' : undefined,
    },
]);
</script>

<template>
    <PageMeta :title="t('Overview')" />
    <UpdateNotice v-if="update" :status="update" short class="mb-4" />
    <div class="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <UCard
            v-for="tile in tiles"
            :key="tile.icon"
            class="relative"
            :class="tile.to ? 'transition hover:ring-primary' : ''"
        >
            <ULink v-if="tile.to" :to="tile.to" class="absolute inset-0 rounded-lg" :aria-label="tile.label" />
            <div>
                <div class="flex items-center gap-3">
                    <UIcon :name="tile.icon" class="size-6 text-primary" />
                    <div>
                        <p class="text-sm text-muted">{{ tile.label }}</p>
                        <p class="text-2xl font-semibold text-highlighted">{{ tile.value }}</p>
                    </div>
                </div>
            </div>
        </UCard>
    </div>

    <ModuleCards :cards="cards" />

    <UCard v-if="approvals.length" class="mt-6">
        <template #header>
            <p class="font-medium text-highlighted">{{ t('Waiting for your approval') }}</p>
        </template>
        <ul class="divide-y divide-default">
            <li
                v-for="approval in approvals"
                :key="`${approval.pageId}-${approval.locale}`"
                class="flex items-center justify-between gap-4 py-2 text-sm"
            >
                <div class="min-w-0">
                    <ULink :to="`/admin/pages/${approval.pageId}/edit`" class="font-medium text-highlighted">
                        {{ approval.pageTitle }}
                    </ULink>
                    <p class="text-xs text-muted">
                        {{ approval.locale ? (LANGUAGE_NAMES[approval.locale] ?? approval.locale) : t('Original') }}
                        · {{ approval.authorName ?? t('Unknown') }}
                    </p>
                </div>
                <LocalTime :value="approval.updatedAt" class="shrink-0 text-xs text-muted" />
            </li>
        </ul>
    </UCard>

    <UCard class="mt-6">
        <template #header>
            <p class="font-medium text-highlighted">{{ t('Recent activity') }}</p>
        </template>
        <ul v-if="activity.length" class="divide-y divide-default">
            <li v-for="entry in activity" :key="entry.id" class="flex items-center justify-between gap-4 py-2 text-sm">
                <ULink
                    v-if="activityLinks[entry.id]"
                    :to="activityLinks[entry.id]"
                    class="text-highlighted hover:underline"
                >
                    {{ entry.description }}
                </ULink>
                <span v-else>{{ entry.description }}</span>
                <LocalTime :value="entry.created_at" class="shrink-0 text-xs text-muted" />
            </li>
        </ul>
        <p v-else class="text-sm text-muted">{{ t('Nothing yet.') }}</p>
    </UCard>
</template>
