<script setup lang="ts">
import type { Approval } from '@/shared/types';
import LocalTime from '@/shared/components/LocalTime.vue';
import { LANGUAGE_NAMES, useI18n } from '@/shared/i18n';

// The overview's queue of changes waiting for approval, for publishers (src/overview.rs).
defineProps<{ data: Approval[] }>();

const { t } = useI18n();
</script>

<template>
    <UCard>
        <template #header>
            <p class="font-medium text-highlighted">{{ t('Waiting for your approval') }}</p>
        </template>
        <ul class="divide-y divide-default">
            <li
                v-for="approval in data"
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
</template>
