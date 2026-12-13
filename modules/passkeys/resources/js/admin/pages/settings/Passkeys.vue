<script setup lang="ts">
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { router } from '@inertiajs/vue3';
import { ref } from 'vue';
import { useI18n } from '@/shared/i18n';
import { usePasskeys } from '../../../passkeys';
import type { Passkey } from '@/shared/types';
import LocalTime from '@/shared/components/LocalTime.vue';
import Placeholders from '@/shared/components/Placeholders.vue';

defineProps<{ passkeys: Passkey[]; available: boolean }>();

const { t } = useI18n();
const passkey = usePasskeys();
const name = ref('');
const errors = ref<Record<string, string>>({});

async function add(): Promise<void> {
    errors.value = {};
    await passkey.register(name.value || t('My passkey'), (failed) => (errors.value = failed));
    if (!passkey.failed.value) name.value = '';
}

const renaming = ref<Passkey | null>(null);
const newName = ref('');
const saving = ref(false);

function startRenaming(item: Passkey): void {
    renaming.value = item;
    newName.value = item.name;
}

function rename(): void {
    const item = renaming.value;
    const next = newName.value.trim();
    if (!item || !next || next === item.name) {
        renaming.value = null;
        return;
    }
    router.put(
        `/settings/passkeys/${item.id}`,
        { name: next },
        {
            preserveScroll: true,
            onStart: () => (saving.value = true),
            onFinish: () => (saving.value = false),
            onSuccess: () => (renaming.value = null),
        },
    );
}
</script>

<template>
    <PageMeta
        :title="t('Passkeys')"
        :description="
            t(`Sign in with your fingerprint, face or device PIN instead of a password. Passkeys can't be phished.`)
        "
    />
    <div class="space-y-6">
        <UAlert
            v-if="!available"
            color="neutral"
            variant="subtle"
            :title="t(`Passkeys aren't available on this address.`)"
        />
        <UAlert
            v-else-if="!passkey.available.value"
            color="neutral"
            variant="subtle"
            :title="t(`This browser doesn't support passkeys.`)"
        />

        <UCard v-if="available && passkey.available.value">
            <form class="space-y-3" @submit.prevent="add">
                <UFormField :label="t('Name')" :error="errors.name || errors.credential">
                    <UInput
                        v-model="name"
                        maxlength="100"
                        :placeholder="t('For example: Work laptop')"
                        class="w-full"
                    />
                </UFormField>
                <p v-if="passkey.failed.value" class="text-sm text-error">{{ t(`That didn't work. Try again.`) }}</p>
                <UButton
                    type="submit"
                    :label="t('Add a passkey')"
                    icon="i-lucide-fingerprint"
                    :loading="passkey.busy.value"
                />
            </form>
        </UCard>

        <ul class="divide-y divide-default rounded-lg border border-default">
            <li v-for="item in passkeys" :key="item.id" class="flex items-center gap-3 p-3">
                <UIcon name="i-lucide-fingerprint" class="size-5 text-muted" />
                <div class="min-w-0 flex-1">
                    <p class="text-sm font-medium">{{ item.name }}</p>
                    <p class="text-xs text-muted">
                        <Placeholders :text="t('Added :date')">
                            <template #date
                                ><LocalTime :value="item.created_at" :options="{ dateStyle: 'medium' }"
                            /></template>
                        </Placeholders>
                        ·
                        <Placeholders v-if="item.last_used_at" :text="t('Last used :date')">
                            <template #date>
                                <LocalTime :value="item.last_used_at" :options="{ dateStyle: 'medium' }" />
                            </template>
                        </Placeholders>
                        <template v-else>{{ t('Never used') }}</template>
                    </p>
                </div>
                <UButton
                    icon="i-lucide-pencil"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    :aria-label="t('Rename')"
                    @click="startRenaming(item)"
                />
                <ConfirmDelete
                    :url="`/settings/passkeys/${item.id}`"
                    :title="t('Remove “:name”?', { name: item.name })"
                    :description="t(`You won't be able to sign in with it any more.`)"
                />
            </li>
            <li v-if="passkeys.length === 0" class="p-3 text-sm text-muted">{{ t('No passkeys yet.') }}</li>
        </ul>
    </div>

    <UModal
        :open="renaming !== null"
        :title="t('Rename the passkey')"
        @update:open="(open: boolean) => !open && (renaming = null)"
    >
        <template #body>
            <form id="rename-passkey" @submit.prevent="rename">
                <UFormField :label="t('Name')">
                    <UInput v-model="newName" maxlength="100" class="w-full" autofocus />
                </UFormField>
            </form>
        </template>
        <template #footer>
            <div class="flex w-full justify-end gap-2">
                <UButton :label="t('Cancel')" color="neutral" variant="outline" @click="renaming = null" />
                <UButton type="submit" form="rename-passkey" :label="t('Save')" :loading="saving" />
            </div>
        </template>
    </UModal>
</template>
