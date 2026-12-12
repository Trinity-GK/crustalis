<script setup lang="ts">
import PageMeta from '@/admin/components/PageMeta.vue';
import { router } from '@inertiajs/vue3';
import { ref } from 'vue';
import { useI18n } from '@/shared/i18n';
import { usePasskeys } from '@/shared/passkeys';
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

function rename(item: Passkey): void {
    const next = window.prompt(t('New name'), item.name)?.trim();
    if (next && next !== item.name) {
        router.put(`/settings/passkeys/${item.id}`, { name: next }, { preserveScroll: true });
    }
}

function remove(item: Passkey): void {
    if (confirm(t(`Remove “:name”? You won't be able to sign in with it any more.`, { name: item.name }))) {
        router.delete(`/settings/passkeys/${item.id}`, { preserveScroll: true });
    }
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
                    @click="rename(item)"
                />
                <UButton
                    :label="t('Remove')"
                    icon="i-lucide-trash-2"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    @click="remove(item)"
                />
            </li>
            <li v-if="passkeys.length === 0" class="p-3 text-sm text-muted">{{ t('No passkeys yet.') }}</li>
        </ul>
    </div>
</template>
