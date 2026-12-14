<script setup lang="ts">
import Icon from '@/shared/components/Icon.vue';
import { router, useForm } from '@inertiajs/vue3';
import { ref } from 'vue';
import InputError from '@/site/components/InputError.vue';
import SettingsLayout from '@/site/layouts/SettingsLayout.vue';
import { Alert, AlertDescription, AlertTitle } from '@/site/components/ui/alert';
import { Badge } from '@/site/components/ui/badge';
import { Button } from '@/site/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/site/components/ui/card';
import { Checkbox } from '@/site/components/ui/checkbox';
import { Input } from '@/site/components/ui/input';
import { Label } from '@/site/components/ui/label';
import { useI18n } from '@/shared/i18n';
import type { OauthConnection } from '@/shared/types';
import LocalTime from '@/shared/components/LocalTime.vue';
import Placeholders from '@/shared/components/Placeholders.vue';

const props = defineProps<{
    connections: { connection: OauthConnection; kind: 'app' | 'token' }[];
    serverUrl: string;
    isStaff: boolean;
    createdToken: string | null;
}>();

const { t } = useI18n();
const copied = ref('');

const form = useForm({ name: '', write: false, expires_in_days: 30 as string | number });

function submit(): void {
    form.post('/settings/ai-assistants', { preserveScroll: true, onSuccess: () => form.reset() });
}

function revoke(connection: OauthConnection): void {
    if (confirm(t(`Disconnect “:name”? It stops working immediately.`, { name: connection.name }))) {
        router.delete(`/settings/ai-assistants/${connection.id}`, { preserveScroll: true });
    }
}

async function copy(text: string, what: string): Promise<void> {
    await navigator.clipboard.writeText(text);
    copied.value = what;
}

const authorization = (token: string): string => `Authorization: Bearer ${token}`;
</script>

<template>
    <SettingsLayout
        :title="t(`AI assistants`)"
        :description="t(`Let AI assistants (MCP clients) work in the CMS as you.`)"
    >
        <div class="grid gap-6">
            <Alert v-if="!isStaff">
                <Icon name="lucide:info" />
                <AlertDescription>{{ t(`Only staff can connect AI assistants.`) }}</AlertDescription>
            </Alert>

            <template v-else>
                <Card>
                    <CardHeader>
                        <CardTitle class="text-base">{{ t(`Connect an assistant`) }}</CardTitle>
                        <CardDescription>
                            {{
                                t(
                                    `Add this address as a custom connector (or MCP server) in your assistant. You sign in here and choose whether it may make changes.`,
                                )
                            }}
                        </CardDescription>
                    </CardHeader>
                    <CardContent class="flex items-center gap-2">
                        <code class="min-w-0 flex-1 truncate rounded bg-muted px-2 py-1 font-mono text-xs">{{
                            serverUrl
                        }}</code>
                        <Button size="sm" variant="outline" @click="copy(serverUrl, 'url')">
                            <Icon name="lucide:copy" />
                            {{ copied === 'url' ? t(`Copied`) : t(`Copy`) }}
                        </Button>
                    </CardContent>
                </Card>

                <Alert v-if="createdToken" class="border-primary/30">
                    <Icon name="lucide:key-round" />
                    <AlertTitle>{{ t(`Copy your new token now`) }}</AlertTitle>
                    <AlertDescription>
                        <p>{{ t(`For your security it won't be shown again.`) }}</p>
                        <div class="mt-2 flex w-full items-center gap-2">
                            <code class="min-w-0 flex-1 truncate rounded bg-muted px-2 py-1 font-mono text-xs">{{
                                createdToken
                            }}</code>
                            <Button size="sm" variant="outline" @click="copy(createdToken, 'token')">
                                <Icon name="lucide:copy" />
                                {{ copied === 'token' ? t(`Copied`) : t(`Copy`) }}
                            </Button>
                        </div>
                        <p class="mt-3">{{ t(`Send it as this header:`) }}</p>
                        <div class="mt-1 flex w-full items-center gap-2">
                            <code class="min-w-0 flex-1 truncate rounded bg-muted px-2 py-1 font-mono text-xs">{{
                                authorization(createdToken)
                            }}</code>
                            <Button size="sm" variant="outline" @click="copy(authorization(createdToken), 'header')">
                                <Icon name="lucide:copy" />
                                {{ copied === 'header' ? t(`Copied`) : t(`Copy`) }}
                            </Button>
                        </div>
                    </AlertDescription>
                </Alert>

                <Card>
                    <CardHeader>
                        <CardTitle class="text-base">{{ t(`Create a token`) }}</CardTitle>
                        <CardDescription>{{ t(`For assistants that can't sign in themselves.`) }}</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <form class="grid gap-4" @submit.prevent="submit">
                            <div class="grid gap-2">
                                <Label for="mcp_token_name">{{ t(`Name`) }}</Label>
                                <Input id="mcp_token_name" v-model="form.name" maxlength="100" required />
                                <InputError :message="form.errors.name" />
                            </div>
                            <Label class="font-normal">
                                <Checkbox v-model="form.write" />
                                {{ t(`Allow changes (otherwise it may only read)`) }}
                            </Label>
                            <div class="grid gap-2">
                                <Label for="mcp_expires">{{ t(`Expires after (days)`) }}</Label>
                                <Input
                                    id="mcp_expires"
                                    v-model="form.expires_in_days"
                                    type="number"
                                    min="1"
                                    max="365"
                                    required
                                    class="w-32"
                                />
                                <InputError :message="form.errors.expires_in_days" />
                            </div>
                            <div>
                                <Button type="submit" :disabled="form.processing">{{ t(`Create token`) }}</Button>
                            </div>
                        </form>
                    </CardContent>
                </Card>
            </template>

            <ul class="divide-y rounded-lg border bg-card">
                <li
                    v-for="{ connection, kind } in connections"
                    :key="connection.id"
                    class="flex items-center gap-4 p-4"
                >
                    <div class="min-w-0 flex-1">
                        <p class="text-sm font-medium">
                            {{ connection.name }}
                            <Badge variant="outline" class="ml-1">{{ kind === 'app' ? t(`App`) : t(`Token`) }}</Badge>
                        </p>
                        <p class="text-xs text-muted-foreground">
                            {{
                                connection.scopes.includes('mcp:write') ? t(`Reads and makes changes`) : t(`Reads only`)
                            }}
                            ·
                            <Placeholders v-if="connection.last_used_at" :text="t(`Last used :date`)">
                                <template #date
                                    ><LocalTime :value="connection.last_used_at" :options="{ dateStyle: 'medium' }" utc
                                /></template>
                            </Placeholders>
                            <template v-else>{{ t(`Never used`) }}</template>
                            <template v-if="connection.expires_at">
                                ·
                                <Placeholders :text="t(`Expires :date`)">
                                    <template #date
                                        ><LocalTime
                                            :value="connection.expires_at"
                                            :options="{ dateStyle: 'medium' }"
                                            utc
                                    /></template>
                                </Placeholders>
                            </template>
                        </p>
                    </div>
                    <Button variant="ghost" size="sm" @click="revoke(connection)">
                        <Icon name="lucide:unplug" />
                        {{ t(`Disconnect`) }}
                    </Button>
                </li>
                <li v-if="connections.length === 0" class="p-4 text-sm text-muted-foreground">
                    {{ t(`No assistants connected.`) }}
                </li>
            </ul>
        </div>
    </SettingsLayout>
</template>
