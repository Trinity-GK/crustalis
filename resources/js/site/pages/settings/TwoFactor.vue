<script setup lang="ts">
import Icon from '@/shared/components/Icon.vue';
import { useForm } from '@inertiajs/vue3';
import InputError from '@/site/components/InputError.vue';
import SettingsLayout from '@/site/layouts/SettingsLayout.vue';
import { Alert, AlertDescription, AlertTitle } from '@/site/components/ui/alert';
import { Badge } from '@/site/components/ui/badge';
import { Button } from '@/site/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/site/components/ui/card';
import { Input } from '@/site/components/ui/input';
import { Label } from '@/site/components/ui/label';
import { useI18n } from '@/shared/i18n';

const { t } = useI18n();

defineProps<{
    enabled: boolean;
    setup: { qrCode: string; setupKey: string } | null;
    recoveryCodes: string[] | null;
    recoveryCodesLeft: number | null;
}>();

const start = useForm({ current_password: '' });
const confirm = useForm({ code: '' });
const regenerate = useForm({ current_password: '' });
const disable = useForm({ current_password: '' });

const keep = { preserveScroll: true };
</script>

<template>
    <SettingsLayout
        :title="t(`Two-factor authentication`)"
        :description="
            t(
                `Add a 6-digit code from an authenticator app (1Password, Google Authenticator, Authy…) to every sign-in.`,
            )
        "
    >
        <div class="grid gap-6">
            <Alert v-if="recoveryCodes" class="border-amber-300 bg-amber-50 text-amber-900">
                <Icon name="lucide:key-round" />
                <AlertTitle>{{ t(`Save these recovery codes now`) }}</AlertTitle>
                <AlertDescription class="text-amber-900">
                    <p>{{ t(`Each one signs you in once if you lose your phone. They won't be shown again.`) }}</p>
                    <ul class="mt-3 grid grid-cols-2 gap-x-6 gap-y-1 font-mono text-sm">
                        <li v-for="code in recoveryCodes" :key="code">{{ code }}</li>
                    </ul>
                </AlertDescription>
            </Alert>

            <!-- On -->
            <template v-if="enabled">
                <div class="flex items-center gap-3">
                    <Badge class="gap-1"><Icon name="lucide:shield-check" class="size-3" /> {{ t(`On`) }}</Badge>
                    <span class="text-sm text-muted-foreground">{{
                        t(`:count recovery codes left`, { count: recoveryCodesLeft ?? 0 })
                    }}</span>
                </div>

                <Card>
                    <CardHeader>
                        <CardTitle class="text-base">{{ t(`New recovery codes`) }}</CardTitle>
                        <CardDescription>{{ t(`Replaces all of your current codes.`) }}</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <form
                            class="grid gap-3"
                            @submit.prevent="
                                regenerate.post('/settings/two-factor/recovery-codes', {
                                    ...keep,
                                    onFinish: () => regenerate.reset(),
                                })
                            "
                        >
                            <Label for="regen_password">{{ t(`Current password`) }}</Label>
                            <Input
                                id="regen_password"
                                v-model="regenerate.current_password"
                                type="password"
                                autocomplete="current-password"
                                required
                            />
                            <InputError :message="regenerate.errors.current_password" />
                            <div>
                                <Button type="submit" variant="outline" :disabled="regenerate.processing">
                                    {{ t(`Generate new codes`) }}
                                </Button>
                            </div>
                        </form>
                    </CardContent>
                </Card>

                <Card class="border-destructive/30">
                    <CardHeader>
                        <CardTitle class="text-base">{{ t(`Turn off two-factor authentication`) }}</CardTitle>
                        <CardDescription>{{
                            t(`Your account will be protected by your password alone.`)
                        }}</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <form
                            class="grid gap-3"
                            @submit.prevent="
                                disable.delete('/settings/two-factor', { ...keep, onFinish: () => disable.reset() })
                            "
                        >
                            <Label for="disable_password">{{ t(`Current password`) }}</Label>
                            <Input
                                id="disable_password"
                                v-model="disable.current_password"
                                type="password"
                                autocomplete="current-password"
                                required
                            />
                            <InputError :message="disable.errors.current_password" />
                            <div>
                                <Button type="submit" variant="destructive" :disabled="disable.processing">
                                    {{ t(`Turn off`) }}
                                </Button>
                            </div>
                        </form>
                    </CardContent>
                </Card>
            </template>

            <!-- Setup in progress -->
            <Card v-else-if="setup">
                <CardHeader>
                    <CardTitle class="text-base">{{ t(`Scan, then confirm`) }}</CardTitle>
                    <CardDescription>
                        {{
                            t(
                                `Scan the QR code with your authenticator app (or type the setup key), then enter the code it shows.`,
                            )
                        }}
                    </CardDescription>
                </CardHeader>
                <CardContent class="grid gap-6">
                    <div class="flex flex-col items-center gap-4 sm:flex-row sm:items-start">
                        <img
                            :src="setup.qrCode"
                            :alt="t(`QR code for your authenticator app`)"
                            class="size-44 rounded-md border bg-white p-2"
                        />
                        <div class="text-sm">
                            <p class="text-muted-foreground">{{ t(`Setup key`) }}</p>
                            <p class="font-mono break-all select-all">{{ setup.setupKey }}</p>
                        </div>
                    </div>

                    <form
                        class="grid gap-3"
                        @submit.prevent="
                            confirm.post('/settings/two-factor/confirmation', {
                                ...keep,
                                onFinish: () => confirm.reset(),
                            })
                        "
                    >
                        <Label for="code">{{ t(`Code from your app`) }}</Label>
                        <Input
                            id="code"
                            v-model="confirm.code"
                            class="font-mono tracking-[0.3em] sm:w-48"
                            inputmode="numeric"
                            maxlength="7"
                            autocomplete="one-time-code"
                            required
                            :aria-invalid="Boolean(confirm.errors.code)"
                        />
                        <InputError :message="confirm.errors.code" />
                        <div>
                            <Button type="submit" :disabled="confirm.processing">{{ t(`Turn on`) }}</Button>
                        </div>
                    </form>
                </CardContent>
            </Card>

            <!-- Off -->
            <form
                v-else
                class="grid gap-3"
                @submit.prevent="start.post('/settings/two-factor', { ...keep, onFinish: () => start.reset() })"
            >
                <Label for="current_password">{{ t(`Current password`) }}</Label>
                <Input
                    id="current_password"
                    v-model="start.current_password"
                    type="password"
                    autocomplete="current-password"
                    required
                    :aria-invalid="Boolean(start.errors.current_password)"
                />
                <InputError :message="start.errors.current_password" />
                <div>
                    <Button type="submit" :disabled="start.processing">{{
                        t(`Set up two-factor authentication`)
                    }}</Button>
                </div>
            </form>
        </div>
    </SettingsLayout>
</template>
