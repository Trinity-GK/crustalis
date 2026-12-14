<script setup lang="ts">
import Icon from '@/shared/components/Icon.vue';
import { Link, router, useForm } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import InputError from '@/site/components/InputError.vue';
import SettingsLayout from '@/site/layouts/SettingsLayout.vue';
import { Alert, AlertDescription, AlertTitle } from '@/site/components/ui/alert';
import { Badge } from '@/site/components/ui/badge';
import { Button } from '@/site/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/site/components/ui/card';
import { Checkbox } from '@/site/components/ui/checkbox';
import { Input } from '@/site/components/ui/input';
import { Label } from '@/site/components/ui/label';
import { useI18n } from '@/shared/i18n';
import type { ApiScope, PersonalAccessToken as ApiToken, ConnectedApp } from '@/shared/types';
import LocalTime from '@/shared/components/LocalTime.vue';
import Placeholders from '@/shared/components/Placeholders.vue';

// Server side: modules/api/src/tokens.rs (apps: connected_apps.rs).
const props = defineProps<{
    tokens: ApiToken[];
    scopes: ApiScope[];
    maxDays: number;
    createdToken: string | null;
    apps: ConnectedApp[];
}>();

const { t } = useI18n();
const copied = ref(false);

const form = useForm({ name: '', abilities: ['profile:read'] as string[], expires_in_days: '' as string | number });

function toggle(ability: string, on: boolean | 'indeterminate'): void {
    form.abilities = on === true ? [...form.abilities, ability] : form.abilities.filter((a) => a !== ability);
}

// A token that can write must expire, within the site's limit (Admin → Settings → API).
const writes = computed(() => props.scopes.some((scope) => scope.writes && form.abilities.includes(scope.key)));

function submit(): void {
    form.post('/settings/api-tokens', { preserveScroll: true, onSuccess: () => form.reset() });
}

function revoke(token: ApiToken): void {
    if (confirm(t(`Revoke “:name”? Apps using it stop working immediately.`, { name: token.name }))) {
        router.delete(`/settings/api-tokens/${token.id}`, { preserveScroll: true });
    }
}

function disconnect(app: ConnectedApp): void {
    if (confirm(t(`Disconnect “:name”? It stops working immediately.`, { name: app.name }))) {
        router.delete(`/settings/connected-apps/${app.id}`, { preserveScroll: true });
    }
}

async function copy(token: string): Promise<void> {
    await navigator.clipboard.writeText(token);
    copied.value = true;
}

function abilityList(json: string): string[] {
    try {
        return JSON.parse(json) as string[];
    } catch {
        return [];
    }
}
</script>

<template>
    <SettingsLayout
        :title="t(`API tokens`)"
        :description="
            t(
                `Tokens let scripts and apps use the API as you: read your account and the site's pages and, where staff allow it, write them.`,
            )
        "
    >
        <div class="grid gap-6">
            <p class="text-sm text-muted-foreground">
                <Link prefetch href="/api/docs" class="underline underline-offset-4">{{ t(`API reference`) }}</Link>
            </p>
            <Alert v-if="createdToken" class="border-primary/30">
                <Icon name="lucide:key-round" />
                <AlertTitle>{{ t(`Copy your new token now`) }}</AlertTitle>
                <AlertDescription>
                    <p>{{ t(`For your security it won't be shown again.`) }}</p>
                    <div class="mt-2 flex w-full items-center gap-2">
                        <code class="min-w-0 flex-1 truncate rounded bg-muted px-2 py-1 font-mono text-xs">{{
                            createdToken
                        }}</code>
                        <Button size="sm" variant="outline" @click="copy(createdToken)">
                            <Icon name="lucide:copy" />
                            {{ copied ? t(`Copied`) : t(`Copy`) }}
                        </Button>
                    </div>
                </AlertDescription>
            </Alert>

            <Card>
                <CardHeader>
                    <CardTitle class="text-base">{{ t(`Create a token`) }}</CardTitle>
                </CardHeader>
                <CardContent>
                    <form class="grid gap-4" @submit.prevent="submit">
                        <div class="grid gap-2">
                            <Label for="token_name">{{ t(`Name`) }}</Label>
                            <Input id="token_name" v-model="form.name" maxlength="100" required />
                            <InputError :message="form.errors.name" />
                        </div>

                        <fieldset class="grid gap-2">
                            <legend class="mb-1 text-sm font-medium">{{ t(`Permissions`) }}</legend>
                            <Label v-for="scope in scopes" :key="scope.key" class="items-start font-normal">
                                <Checkbox
                                    class="mt-0.5"
                                    :model-value="form.abilities.includes(scope.key)"
                                    @update:model-value="(on) => toggle(scope.key, on)"
                                />
                                <span class="grid gap-0.5">
                                    <span> {{ t(scope.title) }} <code class="text-xs">{{ scope.key }}</code> </span>
                                    <span class="text-xs text-muted-foreground">{{ t(scope.description) }}</span>
                                </span>
                            </Label>
                            <InputError :message="form.errors.abilities" />
                        </fieldset>

                        <div class="grid gap-2">
                            <Label for="expires">{{ t(`Expires after (days)`) }}</Label>
                            <Input
                                id="expires"
                                v-model="form.expires_in_days"
                                type="number"
                                min="1"
                                :max="writes ? maxDays : 365"
                                class="w-32"
                                :required="writes"
                                :placeholder="writes ? String(maxDays) : t(`Never`)"
                            />
                            <p v-if="writes" class="text-xs text-muted-foreground">
                                {{ t(`A token that can write must expire, within :days days.`, { days: maxDays }) }}
                            </p>
                            <InputError :message="form.errors.expires_in_days" />
                        </div>

                        <div>
                            <Button type="submit" :disabled="form.processing">{{ t(`Create token`) }}</Button>
                        </div>
                    </form>
                </CardContent>
            </Card>

            <ul class="divide-y rounded-lg border bg-card">
                <li v-for="token in tokens" :key="token.id" class="flex items-center gap-4 p-4">
                    <div class="min-w-0 flex-1">
                        <p class="text-sm font-medium">{{ token.name }}</p>
                        <p class="text-xs text-muted-foreground">
                            <code>{{ token.prefix }}…</code> ·
                            <Placeholders v-if="token.last_used_at" :text="t(`Last used :date`)">
                                <template #date
                                    ><LocalTime :value="token.last_used_at" :options="{ dateStyle: 'medium' }" utc
                                /></template>
                            </Placeholders>
                            <template v-else>{{ t(`Never used`) }}</template>
                            <template v-if="token.expires_at">
                                ·
                                <Placeholders :text="t(`Expires :date`)">
                                    <template #date
                                        ><LocalTime :value="token.expires_at" :options="{ dateStyle: 'medium' }" utc
                                    /></template>
                                </Placeholders>
                            </template>
                        </p>
                        <div class="mt-1 flex gap-1">
                            <Badge v-for="ability in abilityList(token.abilities)" :key="ability" variant="secondary">
                                {{ ability }}
                            </Badge>
                        </div>
                    </div>
                    <Button variant="ghost" size="sm" :aria-label="t(`Revoke`)" @click="revoke(token)">
                        <Icon name="lucide:trash-2" />
                        {{ t(`Revoke`) }}
                    </Button>
                </li>
                <li v-if="tokens.length === 0" class="p-4 text-sm text-muted-foreground">{{ t(`No tokens yet.`) }}</li>
            </ul>

            <section v-if="apps.length" class="grid gap-3">
                <h2 class="text-base font-semibold">{{ t(`Connected apps`) }}</h2>
                <p class="text-sm text-muted-foreground">
                    {{ t(`Apps you approved. They use the API as you, for what you let them.`) }}
                </p>
                <ul class="divide-y rounded-lg border bg-card">
                    <li v-for="app in apps" :key="app.id" class="flex items-center gap-4 p-4">
                        <div class="min-w-0 flex-1">
                            <p class="text-sm font-medium">{{ app.name }}</p>
                            <p class="text-xs text-muted-foreground">
                                <Placeholders v-if="app.lastUsedAt" :text="t(`Last used :date`)">
                                    <template #date
                                        ><LocalTime :value="app.lastUsedAt" :options="{ dateStyle: 'medium' }" utc
                                    /></template>
                                </Placeholders>
                                <template v-else>{{ t(`Never used`) }}</template>
                            </p>
                            <div class="mt-1 flex flex-wrap gap-1">
                                <Badge v-for="scope in app.scopes" :key="scope" variant="secondary">{{ scope }}</Badge>
                            </div>
                        </div>
                        <Button variant="ghost" size="sm" @click="disconnect(app)">
                            <Icon name="lucide:unplug" />
                            {{ t(`Disconnect`) }}
                        </Button>
                    </li>
                </ul>
            </section>
        </div>
    </SettingsLayout>
</template>
