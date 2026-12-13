<script setup lang="ts">
// One of a content type's own fields in the entry form, drawn by its kind (see ContentFields.vue),
// or by a module's `fields/<kind>.vue` when one has it, such as the maps module's place picker.
import { defineAsyncComponent, reactive, ref } from 'vue';
import { fields as moduleInputs } from 'virtual:cms-modules/admin';
import MarkdownEditor from '@modules/pages/resources/js/admin/components/MarkdownEditor.vue';
import MediaPicker from '@/admin/components/MediaPicker.vue';
import AddressInput from '@modules/pages/resources/js/admin/components/AddressInput.vue';
import HoursInput from '@modules/pages/resources/js/admin/components/HoursInput.vue';
import MoneyInput from '@modules/pages/resources/js/admin/components/MoneyInput.vue';
import type { Address, FieldValue, Hours, Money, Place } from '@modules/pages/resources/js/admin/lib/content-fields';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { ContentField, ContentFieldPreviews, ItemPreview, MediaItem, MediaPreview, PageHit } from '@/shared/types';

const props = defineProps<{ field: ContentField; previews: ContentFieldPreviews; disabled?: boolean }>();
const value = defineModel<FieldValue>({ required: true });

const { t } = useI18n();
const filesById = reactive({ ...props.previews.media });
const itemsById = reactive({ ...props.previews.items });
const pickerOpen = ref(false);
const searchText = ref('');
const found = ref<PageHit[]>([]);

const fileOf = (id: number): MediaPreview | undefined => filesById[id];
const itemOf = (id: number): ItemPreview | undefined => itemsById[id];

function set(next: FieldValue): void {
    value.value = next;
}

function text(): string {
    return typeof value.value === 'string' ? value.value : '';
}

function choices(options: Array<[string, string]>): Array<{ value: string; label: string }> {
    return options.map(([option, label]) => ({ value: option, label: t(label) }));
}

const moduleInput = moduleInputs[props.field.kind] ? defineAsyncComponent(moduleInputs[props.field.kind]) : null;

function place(): Place {
    const current = value.value;
    return current && typeof current === 'object' && !Array.isArray(current) ? (current as Place) : {};
}

function setPlace(change: Place): void {
    set({ ...place(), ...change });
}

function setColour(event: Event): void {
    set((event.target as HTMLInputElement).value);
}

/** The ids a media or reference field holds, one or many. */
function ids(): number[] {
    const current = value.value;
    if (Array.isArray(current)) return current.filter((id): id is number => typeof id === 'number');
    return typeof current === 'number' ? [current] : [];
}

const many = () => 'many' in props.field && props.field.many;

function setIds(next: number[]): void {
    set(many() ? next : (next[0] ?? null));
}

function add(id: number): void {
    const list = ids();
    if (!list.includes(id)) setIds(many() ? [...list, id] : [id]);
}

function remove(id: number): void {
    setIds(ids().filter((other) => other !== id));
}

function move(id: number, by: number): void {
    const list = ids();
    const from = list.indexOf(id);
    const to = from + by;
    if (to < 0 || to >= list.length) return;
    list.splice(to, 0, ...list.splice(from, 1));
    setIds(list);
}

function chooseMedia(item: MediaItem): void {
    filesById[item.id] = { name: item.original_name, thumb: item.mime.startsWith('image/') ? item.urls.thumb : null };
    add(item.id);
}

let searchTimer: ReturnType<typeof setTimeout> | undefined;

function search(): void {
    const types = props.field.kind === 'reference' ? props.field.types.join(',') : '';
    clearTimeout(searchTimer);
    searchTimer = setTimeout(async () => {
        const query = new URLSearchParams({ search: searchText.value, types });
        const response = await fetch(`${route('pages.admin.page_search.index')}?${query}`, {
            headers: { Accept: 'application/json' },
        });
        found.value = response.ok ? ((await response.json()) as PageHit[]) : [];
    }, 200);
}

function choose(hit: PageHit): void {
    itemsById[hit.id] = { title: hit.title, content_type: hit.content_type };
    add(hit.id);
    searchText.value = '';
    found.value = [];
}
</script>

<template>
    <component :is="moduleInput" v-if="moduleInput" v-model="value" :field :disabled />
    <UInput
        v-else-if="field.kind === 'text'"
        :model-value="text()"
        @update:model-value="(next: string) => set(next)"
        class="w-full"
        :maxlength="field.max"
        :disabled
    />
    <UTextarea
        v-else-if="field.kind === 'long_text'"
        :model-value="text()"
        @update:model-value="(next: string) => set(next)"
        class="w-full"
        :rows="4"
        :maxlength="field.max"
        :disabled
    />
    <MarkdownEditor
        v-else-if="field.kind === 'markdown'"
        :model-value="text()"
        :rows="6"
        @update:model-value="(next: string) => set(next)"
    />
    <UInputNumber
        v-else-if="field.kind === 'number'"
        :model-value="typeof value === 'number' ? (value as number) : undefined"
        class="w-48"
        :min="field.min"
        :max="field.max"
        :disabled
        @update:model-value="(next: number | null | undefined) => set(next ?? null)"
    />
    <USwitch
        v-else-if="field.kind === 'toggle'"
        :model-value="value === true"
        :label="t(field.label)"
        :disabled
        @update:model-value="(next: boolean) => set(next)"
    />
    <UInput
        v-else-if="field.kind === 'date'"
        :model-value="text()"
        @update:model-value="(next: string) => set(next)"
        type="date"
        class="w-48"
        :disabled
    />
    <UInput
        v-else-if="field.kind === 'date_time'"
        :model-value="text()"
        @update:model-value="(next: string) => set(next)"
        type="datetime-local"
        class="w-60"
        :disabled
    />
    <USelect
        v-else-if="field.kind === 'choice'"
        :model-value="text() || undefined"
        :items="choices(field.options)"
        :placeholder="t('Choose…')"
        class="w-full max-w-xs"
        :disabled
        @update:model-value="(next: string) => set(next)"
    />
    <UInput
        v-else-if="field.kind === 'link'"
        :model-value="text()"
        @update:model-value="(next: string) => set(next)"
        type="url"
        placeholder="https://"
        class="w-full"
        :disabled
    />
    <div v-else-if="field.kind === 'location'" class="grid gap-2 sm:grid-cols-2">
        <UInput
            :model-value="place().name ?? ''"
            :placeholder="t('Name of the place')"
            :aria-label="t('Name of the place')"
            maxlength="200"
            class="sm:col-span-2"
            :disabled
            @update:model-value="(next: string) => setPlace({ name: next })"
        />
        <UInput
            :model-value="place().address ?? ''"
            :placeholder="t('Address')"
            :aria-label="t('Address')"
            maxlength="300"
            class="sm:col-span-2"
            :disabled
            @update:model-value="(next: string) => setPlace({ address: next })"
        />
        <UInput
            :model-value="String(place().lat ?? '')"
            :placeholder="t('Latitude')"
            :aria-label="t('Latitude')"
            inputmode="decimal"
            :disabled
            @update:model-value="(next: string) => setPlace({ lat: next })"
        />
        <UInput
            :model-value="String(place().lng ?? '')"
            :placeholder="t('Longitude')"
            :aria-label="t('Longitude')"
            inputmode="decimal"
            :disabled
            @update:model-value="(next: string) => setPlace({ lng: next })"
        />
    </div>
    <UInput
        v-else-if="field.kind === 'phone'"
        type="tel"
        autocomplete="off"
        :model-value="text()"
        placeholder="+31 20 123 4567"
        :aria-label="t(field.label)"
        class="w-64"
        :disabled
        @update:model-value="(next: string) => set(next)"
    />
    <MoneyInput v-else-if="field.kind === 'money'" v-model="value as Money | null" :label="field.label" :disabled />
    <AddressInput v-else-if="field.kind === 'address'" v-model="value as Address | null" :disabled />
    <HoursInput v-else-if="field.kind === 'hours'" v-model="value as Hours | null" :disabled />
    <div v-else-if="field.kind === 'colour'" class="flex items-center gap-2">
        <input
            type="color"
            class="h-8 w-10 cursor-pointer rounded border border-default bg-transparent"
            :value="text() || '#000000'"
            :aria-label="t(field.label)"
            :disabled="disabled"
            @input="setColour($event)"
        />
        <UInput
            :model-value="text()"
            placeholder="#1e40af"
            class="w-32"
            :disabled
            @update:model-value="(next: string) => set(next)"
        />
    </div>
    <div v-else-if="field.kind === 'media'" class="flex flex-col gap-2">
        <ul v-if="ids().length" class="flex flex-wrap gap-2">
            <li
                v-for="chosen in ids()"
                :key="chosen"
                class="flex w-36 flex-col gap-1 rounded-md border border-default p-1.5 text-xs"
            >
                <img
                    v-if="fileOf(chosen)?.thumb"
                    :src="fileOf(chosen)?.thumb ?? ''"
                    alt=""
                    class="aspect-video w-full rounded object-cover"
                />
                <span class="truncate" :title="fileOf(chosen)?.name">{{ fileOf(chosen)?.name ?? `#${chosen}` }}</span>
                <span v-if="!disabled" class="flex gap-0.5">
                    <UButton
                        v-if="field.many"
                        icon="i-lucide-arrow-left"
                        size="xs"
                        variant="ghost"
                        color="neutral"
                        :aria-label="t('Move earlier')"
                        @click="move(chosen, -1)"
                    />
                    <UButton
                        v-if="field.many"
                        icon="i-lucide-arrow-right"
                        size="xs"
                        variant="ghost"
                        color="neutral"
                        :aria-label="t('Move later')"
                        @click="move(chosen, 1)"
                    />
                    <UButton
                        icon="i-lucide-x"
                        size="xs"
                        variant="ghost"
                        color="neutral"
                        class="ms-auto"
                        :aria-label="t('Remove')"
                        @click="remove(chosen)"
                    />
                </span>
            </li>
        </ul>
        <UButton
            v-if="!disabled && (field.many || !ids().length)"
            icon="i-lucide-image-plus"
            variant="outline"
            color="neutral"
            class="self-start"
            :label="t('Choose from the library')"
            @click="pickerOpen = true"
        />
    </div>
    <div v-else-if="field.kind === 'reference'" class="flex flex-col gap-2">
        <ul v-if="ids().length" class="flex flex-col gap-1">
            <li v-for="chosen in ids()" :key="chosen" class="flex items-center gap-2 text-sm">
                <UIcon name="i-lucide-link-2" class="size-4 text-muted" />
                <span class="flex-1 truncate">{{ itemOf(chosen)?.title ?? `#${chosen}` }}</span>
                <template v-if="!disabled">
                    <UButton
                        v-if="field.many"
                        icon="i-lucide-arrow-up"
                        size="xs"
                        variant="ghost"
                        color="neutral"
                        :aria-label="t('Move earlier')"
                        @click="move(chosen, -1)"
                    />
                    <UButton
                        v-if="field.many"
                        icon="i-lucide-arrow-down"
                        size="xs"
                        variant="ghost"
                        color="neutral"
                        :aria-label="t('Move later')"
                        @click="move(chosen, 1)"
                    />
                    <UButton
                        icon="i-lucide-x"
                        size="xs"
                        variant="ghost"
                        color="neutral"
                        :aria-label="t('Remove')"
                        @click="remove(chosen)"
                    />
                </template>
            </li>
        </ul>
        <div v-if="!disabled && (field.many || !ids().length)" class="relative max-w-md">
            <UInput
                v-model="searchText"
                icon="i-lucide-search"
                :placeholder="t('Search by title…')"
                class="w-full"
                @update:model-value="search()"
                @focus="search()"
            />
            <ul
                v-if="found?.length"
                class="absolute z-10 mt-1 w-full overflow-hidden rounded-md border border-default bg-default shadow-lg"
            >
                <li v-for="hit in found" :key="hit.id">
                    <button
                        type="button"
                        class="w-full px-3 py-1.5 text-start text-sm hover:bg-elevated disabled:opacity-50"
                        :disabled="ids().includes(hit.id)"
                        @click="choose(hit)"
                    >
                        {{ hit.title }}
                    </button>
                </li>
            </ul>
        </div>
    </div>
    <MediaPicker
        v-if="field.kind === 'media'"
        v-model:open="pickerOpen"
        :title="t(field.label)"
        @choose="chooseMedia"
    />
</template>
