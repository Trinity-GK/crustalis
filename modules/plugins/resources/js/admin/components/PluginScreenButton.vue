<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { ref } from 'vue';
import { useI18n } from '@/shared/i18n';
import type { PluginScreenAction } from '@/shared/types';

// One button of a plugin's screen: opens another of its screens, or posts, asking first when the
// plugin wrote a question.
const props = defineProps<{ item: PluginScreenAction; base: string }>();

const { t } = useI18n();
const open = ref(false);
const posting = ref(false);

function post(): void {
    router.post(
        props.base + props.item.action,
        {},
        {
            preserveScroll: true,
            onStart: () => (posting.value = true),
            onFinish: () => {
                posting.value = false;
                open.value = false;
            },
        },
    );
}
</script>

<template>
    <UButton
        v-if="item.method === 'get'"
        :label="item.label"
        :color="item.color ?? 'neutral'"
        variant="outline"
        :to="base + item.action"
    />
    <UModal v-else-if="item.confirm" v-model:open="open" :title="item.label" :description="item.confirm">
        <UButton :label="item.label" :color="item.color ?? 'neutral'" variant="outline" />
        <template #footer>
            <div class="flex w-full justify-end gap-2">
                <UButton :label="t('Cancel')" color="neutral" variant="outline" @click="open = false" />
                <UButton :label="item.label" :color="item.color ?? 'primary'" :loading="posting" @click="post" />
            </div>
        </template>
    </UModal>
    <UButton
        v-else
        :label="item.label"
        :color="item.color ?? 'neutral'"
        variant="outline"
        :loading="posting"
        @click="post"
    />
</template>
