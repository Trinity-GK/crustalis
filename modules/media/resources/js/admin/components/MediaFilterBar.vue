<script setup lang="ts">
// Search, filters and sort for media, on the Media page and in the media picker. Changes go out
// through `change`; the search box waits for Enter or a pause in typing.
import { computed } from 'vue';
import { ANY, type MediaFilterState } from '@modules/media/resources/js/admin/lib/media';
import { useI18n } from '@/shared/i18n';

const filters = defineModel<MediaFilterState>({ required: true });
const props = defineProps<{ imagesOnly?: boolean }>();
const emit = defineEmits<{ change: [] }>();

const { t } = useI18n();

let typing: ReturnType<typeof setTimeout> | undefined;
function searchTyped(): void {
    clearTimeout(typing);
    typing = setTimeout(() => emit('change'), 400);
}

const kinds = computed(() => [
    { label: t('All types'), value: ANY },
    { label: t('Images'), value: 'image' },
    { label: t('Documents'), value: 'document' },
]);
const orientations = computed(() => [
    { label: t('Any shape'), value: ANY },
    { label: t('Landscape'), value: 'landscape' },
    { label: t('Portrait'), value: 'portrait' },
    { label: t('Square'), value: 'square' },
]);
const sizes = computed(() => [
    { label: t('Any size'), value: ANY },
    { label: t('Under 500 KB'), value: 'small' },
    { label: t('500 KB to 5 MB'), value: 'medium' },
    { label: t('Over 5 MB'), value: 'large' },
]);
const dates = computed(() => [
    { label: t('Any time'), value: ANY },
    { label: t('Today'), value: 'day' },
    { label: t('This week'), value: 'week' },
    { label: t('This month'), value: 'month' },
    { label: t('This year'), value: 'year' },
]);
const sorts = computed(() => [
    { label: t('Newest first'), value: 'newest' },
    { label: t('Oldest first'), value: 'oldest' },
    { label: t('Name'), value: 'name' },
    { label: t('Largest first'), value: 'largest' },
    { label: t('Smallest first'), value: 'smallest' },
]);
</script>

<template>
    <div class="flex flex-wrap items-center gap-2">
        <UInput
            v-model="filters.search"
            icon="i-lucide-search"
            :placeholder="t('Search name, alt text or caption')"
            :aria-label="t('Search media')"
            class="min-w-48 flex-1"
            @update:model-value="searchTyped"
            @keydown.enter.prevent="emit('change')"
        />
        <USelect
            v-if="!props.imagesOnly"
            v-model="filters.kind"
            :items="kinds"
            :aria-label="t('Type')"
            class="w-36"
            @update:model-value="emit('change')"
        />
        <USelect
            v-model="filters.orientation"
            :items="orientations"
            :aria-label="t('Shape')"
            class="w-36"
            @update:model-value="emit('change')"
        />
        <USelect
            v-model="filters.size"
            :items="sizes"
            :aria-label="t('File size')"
            class="w-40"
            @update:model-value="emit('change')"
        />
        <USelect
            v-model="filters.date"
            :items="dates"
            :aria-label="t('Uploaded')"
            class="w-36"
            @update:model-value="emit('change')"
        />
        <USelect
            v-model="filters.sort"
            :items="sorts"
            :aria-label="t('Sort')"
            class="w-40"
            @update:model-value="emit('change')"
        />
        <USwitch v-model="filters.unused" :label="t('Unused only')" @update:model-value="emit('change')" />
        <USwitch v-model="filters.no_alt" :label="t('Missing alt text')" @update:model-value="emit('change')" />
    </div>
</template>
