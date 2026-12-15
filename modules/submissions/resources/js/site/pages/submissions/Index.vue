<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { Badge } from '@/site/components/ui/badge';
import { useI18n } from '@/shared/i18n';
import type { MemberEntry, OpenType, SubmissionState } from '@/shared/types';
import LocalTime from '@/shared/components/LocalTime.vue';

// Server side: modules/submissions/src/entries.rs.
defineProps<{
    entries: MemberEntry[];
    types: OpenType[];
}>();

const { t } = useI18n();

const states: Record<SubmissionState, string> = {
    draft: 'Draft',
    waiting: 'Waiting for review',
    live: 'Live',
    returned: 'Sent back',
};
</script>

<template>
    <SiteLayout :title="t(`Your submissions`)" noindex>
        <h1 class="text-3xl font-semibold tracking-tight">{{ t(`Your submissions`) }}</h1>
        <p class="mt-1 text-muted-foreground">
            {{ t(`What you write here appears on the site once it's sent and, where staff check first, approved.`) }}
        </p>

        <div v-if="types.length" class="mt-6 flex flex-wrap gap-2">
            <Link
                v-for="type in types"
                :key="type.key"
                :href="`/submissions/create?kind=${encodeURIComponent(type.key)}`"
                class="inline-flex h-9 items-center rounded-md bg-primary px-4 text-sm font-medium text-primary-foreground hover:bg-primary/90"
            >
                {{ t(`New :type`, { type: type.singular.toLowerCase() }) }}
            </Link>
        </div>
        <p v-else class="mt-6 text-sm text-muted-foreground">
            {{ t(`There's nothing members can post on this site at the moment.`) }}
        </p>

        <ul v-if="entries.length" class="mt-8 divide-y rounded-md border">
            <li v-for="entry in entries" :key="entry.id" class="grid gap-1 p-4">
                <div class="flex flex-wrap items-center gap-2">
                    <Link
                        :href="`/submissions/${entry.id}/edit`"
                        class="font-medium underline-offset-4 hover:underline"
                    >
                        {{ entry.title }}
                    </Link>
                    <Badge
                        :variant="
                            entry.state === 'returned' || entry.removed
                                ? 'destructive'
                                : entry.state === 'live'
                                  ? 'default'
                                  : 'secondary'
                        "
                    >
                        {{ entry.removed ? t(`Removed by staff`) : t(states[entry.state]) }}
                    </Badge>
                </div>
                <p class="text-sm text-muted-foreground">
                    {{ entry.kind }} ·
                    <LocalTime :value="entry.updatedAt" :options="{ dateStyle: 'medium' }" />
                    <template v-if="entry.url">
                        ·
                        <a :href="entry.url" class="text-primary underline-offset-4 hover:underline">{{
                            t(`View on the site`)
                        }}</a>
                    </template>
                </p>
                <p v-if="entry.state === 'returned' && entry.reason" class="text-sm">
                    <span class="font-medium">{{ t(`Staff said:`) }}</span> {{ entry.reason }}
                </p>
            </li>
        </ul>
        <p v-else-if="types.length" class="mt-8 text-sm text-muted-foreground">
            {{ t(`You haven't written anything yet.`) }}
        </p>
    </SiteLayout>
</template>
