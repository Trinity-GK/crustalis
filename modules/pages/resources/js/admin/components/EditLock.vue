<script setup lang="ts">
import { useHttp, usePage } from '@inertiajs/vue3';
import { onBeforeUnmount, onMounted, ref, watchEffect } from 'vue';
import { useI18n } from '@/shared/i18n';
import { usePresence } from '@/shared/realtime';
import type { LockClaim, LockHolder, SharedProps } from '@/shared/types';

// The editor's soft lock (`models::PageLock`). While held, a heartbeat renews it every half minute
// as long as the editor is active; idle or gone, it lapses on the server. Someone else's lock makes
// the form read-only until "Take over"; being taken over keeps the form's text so it can be copied.
// Without `lock`, the editor didn't claim it when the page loaded (a shared page whose body can't
// be shared falls back to it), so it's claimed here.
const props = defineProps<{ pageId: number; lock?: LockClaim | null }>();
const held = defineModel<boolean>('held', { required: true });
const readOnly = defineModel<boolean>('readOnly', { required: true });

type LockTaken = { page_id: number; from: number; by: string };

const HEARTBEAT_MS = 30_000;
const IDLE_MS = 5 * 60_000;

const { t } = useI18n();
const page = usePage<SharedProps>();
const holder = ref<LockHolder | null>(props.lock?.holder ?? null);
const takenBy = ref<string | null>(null);
const url = `/admin/pages/${props.pageId}/lock`;
const claimRequest = useHttp<{ take_over: boolean }, LockClaim>('post', url, { take_over: false });
const releaseRequest = useHttp<Record<string, never>, LockClaim>('delete', url, {});

held.value = props.lock?.held ?? false;
watchEffect(() => (readOnly.value = !held.value && !takenBy.value));

usePresence<LockTaken>(`pages.${props.pageId}`, page.props.auth.user?.id, {
    PageLockTaken: (event) => {
        if (event.from !== page.props.auth.user?.id) return;
        held.value = false;
        takenBy.value = event.by;
    },
});

async function claim(takeOver: boolean): Promise<void> {
    claimRequest.take_over = takeOver;
    const result = await claimRequest.submit();
    held.value = result.held;
    holder.value = result.holder;
    if (result.held) takenBy.value = null;
}

let lastActive = Date.now();
const markActive = () => (lastActive = Date.now());
let timer: ReturnType<typeof setInterval> | undefined;

// Renews a held lock while the editor is active. A free lock is picked up only by someone whose
// form isn't holding copied-over text, so a taken-over editor stays read-only until they reload.
function tick(): void {
    if (Date.now() - lastActive > IDLE_MS || takenBy.value) return;
    void claim(false).catch(() => {});
}

function release(): void {
    if (held.value) void releaseRequest.submit().catch(() => {});
}

onMounted(() => {
    for (const event of ['keydown', 'pointerdown', 'input']) window.addEventListener(event, markActive);
    window.addEventListener('pagehide', release);
    timer = setInterval(tick, HEARTBEAT_MS);
    if (!props.lock) void claim(false).catch(() => {});
});

onBeforeUnmount(() => {
    for (const event of ['keydown', 'pointerdown', 'input']) window.removeEventListener(event, markActive);
    window.removeEventListener('pagehide', release);
    clearInterval(timer);
    release();
});
</script>

<template>
    <UAlert
        v-if="takenBy"
        class="mb-6 max-w-3xl"
        color="warning"
        variant="subtle"
        icon="i-lucide-lock"
        :title="t(':name took over editing this page.', { name: takenBy })"
        :description="t('Your form keeps your text so you can copy it, but it can no longer be saved.')"
        :actions="[{ label: t('Take back'), color: 'warning', variant: 'solid', onClick: () => claim(true) }]"
        data-test="lock-taken"
    />
    <UAlert
        v-else-if="!held"
        class="mb-6 max-w-3xl"
        color="info"
        variant="subtle"
        icon="i-lucide-lock"
        :title="t(':name is editing this page.', { name: holder?.name ?? t('Someone') })"
        :description="
            t('The form is read-only so you don\'t overwrite each other. Take over to edit it; they will be told.')
        "
        :actions="[{ label: t('Take over'), color: 'info', variant: 'solid', onClick: () => claim(true) }]"
        data-test="lock-held"
    />
</template>
