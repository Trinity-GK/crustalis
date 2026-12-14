<script setup lang="ts">
// New folder, and renaming, moving or deleting the open one, on the Media page.
import { router, useForm } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import { folderTree } from '@modules/media/resources/js/admin/lib/media';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { MediaFolder } from '@/shared/types';

const props = defineProps<{ folders: MediaFolder[]; current: number | null }>();
const emit = defineEmits<{ deleted: [parent: number | null] }>();

const { t } = useI18n();
const TOP = 'top';

const folder = computed(() => props.folders.find((f) => f.id === props.current) ?? null);
const editing = ref<'create' | 'edit' | null>(null);
const form = useForm({ name: '', parent: TOP as string });

// Where a folder can go: anywhere but inside itself.
const places = computed(() => {
    const blocked = new Set<number>();
    if (editing.value === 'edit' && folder.value) {
        for (const { folder: f } of folderTree(props.folders, folder.value.id)) blocked.add(f.id);
        blocked.add(folder.value.id);
    }
    return [
        { label: t('Media (top level)'), value: TOP },
        ...folderTree(props.folders)
            .filter(({ folder: f }) => !blocked.has(f.id))
            .map(({ folder: f, depth }) => ({ label: `${'— '.repeat(depth)}${f.name}`, value: String(f.id) })),
    ];
});

function openCreate(): void {
    form.clearErrors();
    form.name = '';
    form.parent = props.current ? String(props.current) : TOP;
    editing.value = 'create';
}

function openEdit(): void {
    if (!folder.value) return;
    form.clearErrors();
    form.name = folder.value.name;
    form.parent = folder.value.parent_id ? String(folder.value.parent_id) : TOP;
    editing.value = 'edit';
}

function save(): void {
    const options = { preserveScroll: true, onSuccess: () => (editing.value = null) };
    form.transform((data) => ({ name: data.name, parent_id: data.parent === TOP ? null : Number(data.parent) }));
    if (editing.value === 'edit' && folder.value) {
        form.put(route('media.admin.media_folders.update', { media_folder: folder.value.id }), options);
    } else {
        form.post(route('media.admin.media_folders.store'), options);
    }
}

// The server names the field `parent_id`; the form calls it `parent`.
const parentError = computed(() => (form.errors as Record<string, string | undefined>).parent_id);

const deleting = ref(false);
const moveContents = ref(false);
const deleteError = ref('');

function destroy(): void {
    if (!folder.value) return;
    const parent = folder.value.parent_id;
    router.delete(route('media.admin.media_folders.destroy', { media_folder: folder.value.id }), {
        data: { move_contents: moveContents.value },
        preserveScroll: true,
        onError: (errors) => (deleteError.value = errors.move_contents ?? ''),
        onSuccess: () => {
            deleting.value = false;
            emit('deleted', parent);
        },
    });
}
</script>

<template>
    <div class="flex flex-wrap gap-1">
        <UButton
            :label="t('New folder')"
            icon="i-lucide-folder-plus"
            size="sm"
            color="neutral"
            variant="outline"
            @click="openCreate"
        />
        <template v-if="folder">
            <UButton
                icon="i-lucide-pencil"
                size="sm"
                color="neutral"
                variant="ghost"
                :aria-label="t('Rename or move folder')"
                @click="openEdit"
            />
            <UButton
                icon="i-lucide-trash-2"
                size="sm"
                color="error"
                variant="ghost"
                :aria-label="t('Delete folder')"
                @click="((deleting = true), (deleteError = ''), (moveContents = false))"
            />
        </template>
    </div>

    <UModal
        :open="editing !== null"
        :title="editing === 'edit' ? t('Rename or move folder') : t('New folder')"
        @update:open="(open: boolean) => !open && (editing = null)"
    >
        <template #body>
            <form id="media-folder-form" class="space-y-4" @submit.prevent="save">
                <UFormField :label="t('Name')" name="name" :error="form.errors.name">
                    <UInput v-model="form.name" maxlength="100" class="w-full" autofocus />
                </UFormField>
                <UFormField :label="t('Inside')" name="parent_id" :error="parentError">
                    <USelect v-model="form.parent" :items="places" class="w-full" />
                </UFormField>
            </form>
        </template>
        <template #footer>
            <div class="flex w-full justify-end gap-2">
                <UButton :label="t('Cancel')" color="neutral" variant="outline" @click="editing = null" />
                <UButton type="submit" form="media-folder-form" :label="t('Save')" :loading="form.processing" />
            </div>
        </template>
    </UModal>

    <UModal v-model:open="deleting" :title="t('Delete :name?', { name: folder?.name ?? '' })">
        <template #body>
            <div class="space-y-3">
                <p class="text-sm text-muted">{{ t('Only an empty folder can be deleted.') }}</p>
                <UCheckbox v-model="moveContents" :label="t('Move what is inside to the parent folder first')" />
                <p v-if="deleteError" class="text-sm text-error">{{ deleteError }}</p>
            </div>
        </template>
        <template #footer>
            <div class="flex w-full justify-end gap-2">
                <UButton :label="t('Cancel')" color="neutral" variant="outline" @click="deleting = false" />
                <UButton :label="t('Delete')" color="error" @click="destroy" />
            </div>
        </template>
    </UModal>
</template>
