<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { ref } from 'vue';
import { useI18n } from '@/shared/i18n';

const props = defineProps<{ url: string; title: string; description: string }>();

const { t } = useI18n();
const open = ref(false);
const deleting = ref(false);

function confirm(): void {
    router.delete(props.url, {
        preserveScroll: true,
        onStart: () => (deleting.value = true),
        onFinish: () => {
            deleting.value = false;
            open.value = false;
        },
    });
}
</script>

<template>
    <UModal v-model:open="open" :title="title" :description="description">
        <UButton icon="i-lucide-trash-2" color="error" variant="ghost" size="sm" :aria-label="t('Delete')" />

        <template #footer>
            <div class="flex w-full justify-end gap-2">
                <UButton :label="t('Cancel')" color="neutral" variant="outline" @click="open = false" />
                <UButton :label="t('Delete')" color="error" :loading="deleting" @click="confirm" />
            </div>
        </template>
    </UModal>
</template>
