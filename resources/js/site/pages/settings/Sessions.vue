<script setup lang="ts">
import { Laptop, LogOut } from '@lucide/vue';
import { router, useForm } from '@inertiajs/vue3';
import InputError from '@/site/components/InputError.vue';
import SettingsLayout from '@/site/layouts/SettingsLayout.vue';
import { Badge } from '@/site/components/ui/badge';
import { Button } from '@/site/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/site/components/ui/card';
import { Input } from '@/site/components/ui/input';
import { Label } from '@/site/components/ui/label';
import { formatDate, useI18n } from '@/shared/i18n';
import type { BrowserSession } from '@/shared/types';

defineProps<{ sessions: BrowserSession[] }>();

const { t, locale } = useI18n();
const others = useForm({ current_password: '' });

function signOut(session: BrowserSession): void {
    router.delete(`/settings/sessions/${session.id}`, { preserveScroll: true });
}

function lastActive(date: string): string {
    return formatDate(date, locale.value, { dateStyle: 'medium', timeStyle: 'short', timeZoneName: 'short' });
}
</script>

<template>
    <SettingsLayout
        :title="t(`Sessions and devices`)"
        :description="t(`Where you're signed in right now. Sign out anything you don't recognise.`)"
    >
        <div class="grid gap-6">
            <ul class="divide-y rounded-lg border bg-card">
                <li v-for="session in sessions" :key="session.id" class="flex items-center gap-4 p-4">
                    <Laptop class="size-5 shrink-0 text-muted-foreground" />
                    <div class="min-w-0 flex-1">
                        <p class="flex items-center gap-2 text-sm font-medium">
                            {{ session.device }}
                            <Badge v-if="session.isCurrent" variant="secondary">{{ t(`This device`) }}</Badge>
                        </p>
                        <p class="text-xs text-muted-foreground">
                            {{ session.ipAddress ?? t(`Unknown location`) }} · {{ t(`Last active`) }}
                            {{ lastActive(session.lastActive) }}
                        </p>
                    </div>
                    <Button
                        v-if="!session.isCurrent"
                        variant="ghost"
                        size="sm"
                        :aria-label="t(`Sign out this device`)"
                        @click="signOut(session)"
                    >
                        <LogOut />
                        {{ t(`Sign out`) }}
                    </Button>
                </li>
                <li v-if="sessions.length === 0" class="p-4 text-sm text-muted-foreground">
                    {{ t(`No active sessions.`) }}
                </li>
            </ul>

            <Card>
                <CardHeader>
                    <CardTitle class="text-base">{{ t(`Sign out everywhere else`) }}</CardTitle>
                    <CardDescription>{{
                        t(`Every other browser and app will need your password again.`)
                    }}</CardDescription>
                </CardHeader>
                <CardContent>
                    <form
                        class="grid gap-3"
                        @submit.prevent="
                            others.delete('/settings/sessions', {
                                preserveScroll: true,
                                onFinish: () => others.reset(),
                            })
                        "
                    >
                        <Label for="others_password">{{ t(`Current password`) }}</Label>
                        <Input
                            id="others_password"
                            v-model="others.current_password"
                            type="password"
                            autocomplete="current-password"
                            required
                        />
                        <InputError :message="others.errors.current_password" />
                        <div>
                            <Button type="submit" variant="outline" :disabled="others.processing">
                                {{ t(`Sign out other devices`) }}
                            </Button>
                        </div>
                    </form>
                </CardContent>
            </Card>
        </div>
    </SettingsLayout>
</template>
