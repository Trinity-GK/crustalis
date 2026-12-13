<script setup lang="ts">
import { router, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import { useI18n } from '@/shared/i18n';
import { usePresence } from '@/shared/realtime';
import type { SharedProps } from '@/shared/types';

// Who else has this page open, and a warning when one of them saves, so two editors don't
// silently overwrite each other. Shows nothing when live updates are off.
// `shared`: the page is edited together (a module's `EditingSession.vue`), so a save reaches
// everyone's form by itself and needs no warning here.
const props = defineProps<{ pageId: number; shared?: boolean }>();

type PageSaved = { page_id: number; by: string; proposed: boolean };

const { t } = useI18n();
const page = usePage<SharedProps>();
const saved = ref<PageSaved | null>(null);

const { others } = usePresence<PageSaved>(`pages.${props.pageId}`, page.props.auth.user?.id, {
    PageSaved: (event) => {
        if (!props.shared) saved.value = event;
    },
});

const names = computed(() => others.value.map((member) => member.name).join(', '));

function loadLatest() {
    saved.value = null;
    router.visit(page.url, { preserveState: false, preserveScroll: true });
}
</script>

<template>
    <div v-if="others.length || saved" class="mb-6 max-w-3xl space-y-3">
        <UAlert
            v-if="saved"
            color="warning"
            variant="subtle"
            icon="i-lucide-triangle-alert"
            :title="
                saved.proposed
                    ? t(':name sent changes to this page for approval.', { name: saved.by })
                    : t(':name saved this page.', { name: saved.by })
            "
            :description="
                t(
                    'Your unsaved edits are still here. Load the latest version before saving to avoid overwriting theirs.',
                )
            "
            :actions="[{ label: t('Load latest version'), color: 'warning', variant: 'solid', onClick: loadLatest }]"
        />
        <div v-else class="flex items-center gap-2 text-sm text-muted">
            <UAvatarGroup size="2xs" :max="4">
                <UAvatar v-for="member in others" :key="member.id" :alt="member.name" />
            </UAvatarGroup>
            <span>{{ t('Also editing: :names', { names }) }}</span>
        </div>
    </div>
</template>
