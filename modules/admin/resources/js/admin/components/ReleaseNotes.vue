<script setup lang="ts">
import { computed, ref } from 'vue';
import ReleaseText from '@/admin/components/ReleaseText.vue';
import LocalTime from '@/shared/components/LocalTime.vue';
import { useI18n } from '@/shared/i18n';
import type { Note, NoteKind, Release } from '@/shared/types';

// One release's notes (src/support/release_notes.rs): those about this site first, and those about
// modules it doesn't have behind a button.
const props = defineProps<{ release: Release }>();

const { t } = useI18n();
const showAll = ref(false);

const here = computed(() => props.release.notes.filter((note) => note.here));
const elsewhere = computed(() => props.release.notes.filter((note) => !note.here));
const shown = computed(() => (showAll.value ? props.release.notes : here.value));

function kind(note: Note): { label: string; color: 'error' | 'success' | 'warning' } | null {
    const kinds: Record<NoteKind, { label: string; color: 'error' | 'success' | 'warning' } | null> = {
        security: { label: t('Security'), color: 'error' },
        fixed: { label: t('Fixed'), color: 'success' },
        upgrade: { label: t('Upgrade note'), color: 'warning' },
        change: null,
    };
    return kinds[note.kind];
}
</script>

<template>
    <section class="space-y-3">
        <div class="flex flex-wrap items-baseline justify-between gap-2">
            <h3 class="font-medium text-highlighted">{{ release.name }}</h3>
            <span class="text-xs text-muted">
                <LocalTime v-if="release.publishedAt" :value="release.publishedAt" :options="{ dateStyle: 'medium' }" />
                <template v-if="release.url">
                    ·
                    <a :href="release.url" target="_blank" rel="noopener noreferrer" class="underline">
                        {{ t('Release notes') }}
                    </a>
                </template>
            </span>
        </div>
        <p v-if="release.summary" class="text-sm">
            <ReleaseText :text="release.summary" :docs-url="release.docsUrl" />
        </p>

        <ul v-if="shown.length" class="space-y-3 text-sm">
            <li v-for="(note, index) in shown" :key="index" :class="{ 'opacity-60': !note.here }">
                <p>
                    <UBadge v-if="kind(note)" :color="kind(note)!.color" variant="subtle" size="sm" class="me-1.5">
                        {{ kind(note)!.label }}
                    </UBadge>
                    <UBadge
                        v-for="name in note.modules"
                        :key="name"
                        color="neutral"
                        variant="outline"
                        size="sm"
                        class="me-1.5"
                    >
                        {{ name }}
                    </UBadge>
                    <span v-if="!note.here" class="me-1.5 text-xs text-muted">{{ t('Not on this site') }}</span>
                    <ReleaseText v-if="note.text" :text="note.text" :docs-url="release.docsUrl" />
                </p>
                <ul v-if="note.details.length" class="mt-1 list-disc space-y-1 ps-5 text-muted">
                    <li v-for="(detail, at) in note.details" :key="at">
                        <ReleaseText :text="detail" :docs-url="release.docsUrl" />
                    </li>
                </ul>
                <div
                    v-if="note.upgrade"
                    class="mt-2 rounded-md border border-warning/40 bg-warning/5 p-2"
                    :class="{ 'border-default bg-transparent': !note.here }"
                >
                    <p class="text-xs font-medium text-warning">
                        {{ t('When you update') }}
                    </p>
                    <p>
                        <ReleaseText :text="note.upgrade" :docs-url="release.docsUrl" />
                    </p>
                </div>
            </li>
        </ul>
        <p v-else-if="!release.notes.length" class="text-sm text-muted">
            {{ t('No notes came with this release.') }}
        </p>

        <UButton
            v-if="elsewhere.length"
            :label="
                showAll
                    ? t('Only what concerns this site')
                    : t('Also show :count notes about modules this site doesn’t have', {
                          count: elsewhere.length,
                      })
            "
            :icon="showAll ? 'i-lucide-chevron-up' : 'i-lucide-chevron-down'"
            color="neutral"
            variant="link"
            size="sm"
            class="px-0"
            @click="showAll = !showAll"
        />
    </section>
</template>
