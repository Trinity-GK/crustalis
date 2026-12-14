<script setup lang="ts">
// Picks one of the icons editors may use in content (`icons`: a module's content_icons.json, which the
// build bundles and the server accepts). The model is the icon's name, or null for none.
import { computed, ref } from 'vue';
import Icon from '@/shared/components/Icon.vue';
import { useI18n } from '@/shared/i18n';

const props = defineProps<{ icons: string[] }>();
const model = defineModel<string | null>({ required: true });

const { t } = useI18n();
const open = ref(false);
const search = ref('');

const shown = computed(() => {
    const words = search.value.trim().toLowerCase();
    return words ? props.icons.filter((name) => name.includes(words)) : props.icons;
});

function label(name: string): string {
    return name.split(':')[1]?.replaceAll('-', ' ') ?? name;
}

function choose(name: string | null): void {
    model.value = name;
    open.value = false;
    search.value = '';
}
</script>

<template>
    <UPopover v-model:open="open">
        <UButton color="neutral" variant="outline" class="w-full justify-start">
            <Icon v-if="model" :name="model" class="size-4" />
            <span :class="model ? undefined : 'text-muted'">{{ model ? label(model) : t('No icon') }}</span>
        </UButton>

        <template #content>
            <div class="w-72 space-y-2 p-2">
                <UInput v-model="search" :placeholder="t('Search icons')" icon="i-lucide-search" class="w-full" />
                <div class="grid max-h-56 grid-cols-6 gap-1 overflow-y-auto">
                    <UButton
                        v-for="name in shown"
                        :key="name"
                        :color="name === model ? 'primary' : 'neutral'"
                        :variant="name === model ? 'soft' : 'ghost'"
                        :aria-label="label(name)"
                        :title="label(name)"
                        class="justify-center"
                        @click="choose(name)"
                    >
                        <Icon :name="name" class="size-5" />
                    </UButton>
                </div>
                <p v-if="!shown.length" class="text-sm text-muted">{{ t('No icons match.') }}</p>
                <UButton
                    v-if="model"
                    :label="t('Remove icon')"
                    color="neutral"
                    variant="link"
                    icon="i-lucide-x"
                    @click="choose(null)"
                />
            </div>
        </template>
    </UPopover>
</template>
