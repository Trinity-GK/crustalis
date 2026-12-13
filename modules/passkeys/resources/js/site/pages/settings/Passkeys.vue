<script setup lang="ts">
import Icon from '@/shared/components/Icon.vue';
import { router } from '@inertiajs/vue3';
import { ref } from 'vue';
import InputError from '@/site/components/InputError.vue';
import SettingsLayout from '@/site/layouts/SettingsLayout.vue';
import { Alert, AlertDescription } from '@/site/components/ui/alert';
import { Button } from '@/site/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/site/components/ui/card';
import { Input } from '@/site/components/ui/input';
import { Label } from '@/site/components/ui/label';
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
    await passkey.register(name.value || t(`My passkey`), (failed) => (errors.value = failed));
    if (!passkey.failed.value) name.value = '';
}

function rename(item: Passkey): void {
    const next = window.prompt(t(`New name`), item.name)?.trim();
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
    <SettingsLayout
        :title="t(`Passkeys`)"
        :description="
            t(`Sign in with your fingerprint, face or device PIN instead of a password. Passkeys can't be phished.`)
        "
    >
        <div class="grid gap-6">
            <Alert v-if="!available">
                <AlertDescription>{{ t(`Passkeys aren't available on this address.`) }}</AlertDescription>
            </Alert>
            <Alert v-else-if="!passkey.available.value">
                <AlertDescription>{{ t(`This browser doesn't support passkeys.`) }}</AlertDescription>
            </Alert>

            <Card v-if="available && passkey.available.value">
                <CardHeader>
                    <CardTitle class="text-base">{{ t(`Add a passkey`) }}</CardTitle>
                </CardHeader>
                <CardContent>
                    <form class="grid gap-4" @submit.prevent="add">
                        <div class="grid gap-2">
                            <Label for="passkey_name">{{ t(`Name`) }}</Label>
                            <Input
                                id="passkey_name"
                                v-model="name"
                                maxlength="100"
                                :placeholder="t(`For example: Work laptop`)"
                            />
                            <InputError :message="errors.name" />
                            <InputError :message="errors.credential" />
                            <InputError v-if="passkey.failed.value" :message="t(`That didn't work. Try again.`)" />
                        </div>
                        <div>
                            <Button type="submit" :disabled="passkey.busy.value">
                                <Icon name="lucide:fingerprint" />
                                {{ t(`Add a passkey`) }}
                            </Button>
                        </div>
                    </form>
                </CardContent>
            </Card>

            <ul class="divide-y rounded-lg border bg-card">
                <li v-for="item in passkeys" :key="item.id" class="flex items-center gap-4 p-4">
                    <Icon name="lucide:fingerprint" class="size-5 text-muted-foreground" />
                    <div class="min-w-0 flex-1">
                        <p class="text-sm font-medium">{{ item.name }}</p>
                        <p class="text-xs text-muted-foreground">
                            <Placeholders :text="t(`Added :date`)">
                                <template #date
                                    ><LocalTime :value="item.created_at" :options="{ dateStyle: 'medium' }" utc
                                /></template>
                            </Placeholders>
                            ·
                            <Placeholders v-if="item.last_used_at" :text="t(`Last used :date`)">
                                <template #date>
                                    <LocalTime :value="item.last_used_at" :options="{ dateStyle: 'medium' }" utc />
                                </template>
                            </Placeholders>
                            <template v-else>{{ t(`Never used`) }}</template>
                        </p>
                    </div>
                    <Button variant="ghost" size="sm" :aria-label="t(`Rename`)" @click="rename(item)">
                        <Icon name="lucide:pencil" />
                    </Button>
                    <Button variant="ghost" size="sm" :aria-label="t(`Remove`)" @click="remove(item)">
                        <Icon name="lucide:trash-2" />
                        {{ t(`Remove`) }}
                    </Button>
                </li>
                <li v-if="passkeys.length === 0" class="p-4 text-sm text-muted-foreground">
                    {{ t(`No passkeys yet.`) }}
                </li>
            </ul>
        </div>
    </SettingsLayout>
</template>
