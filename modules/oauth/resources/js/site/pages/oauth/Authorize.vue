<script setup lang="ts">
import Icon from '@/shared/components/Icon.vue';
import { router } from '@inertiajs/vue3';
import { ref } from 'vue';
import AuthLayout from '@/site/layouts/AuthLayout.vue';
import { Alert, AlertDescription } from '@/site/components/ui/alert';
import { Button } from '@/site/components/ui/button';
import { Checkbox } from '@/site/components/ui/checkbox';
import { Label } from '@/site/components/ui/label';
import { useI18n } from '@/shared/i18n';

type Scope = { key: string; title: string; optional: boolean };

// What the app sent; posted back unchanged with the answer. The server it asks for chose the
// scopes and their wording (OauthHooks::oauth_consent).
const props = defineProps<{
    app?: string;
    // Staff registered it for this site, rather than it registering itself.
    registered?: boolean;
    returnsTo?: string;
    consent?: { scopes: Scope[]; disconnectAt: string };
    request?: Record<string, string | null>;
    problem: string | null;
    cancel: string | null;
}>();

const { t } = useI18n();
// Optional scopes, such as making changes, only when the person ticks them: a click on Connect
// never grants them by itself.
const allowed = ref<string[]>([]);
const processing = ref(false);

function toggle(key: string, on: boolean | 'indeterminate'): void {
    allowed.value = on === true ? [...allowed.value, key] : allowed.value.filter((scope) => scope !== key);
}

function answer(approve: boolean): void {
    processing.value = true;
    router.post(
        '/oauth/authorize',
        { ...props.request, approve, allowed: allowed.value },
        { onFinish: () => (processing.value = false) },
    );
}
</script>

<template>
    <AuthLayout v-if="problem" :title="t(`Can't connect`)">
        <p class="text-sm">{{ problem }}</p>
        <Button v-if="cancel" as="a" :href="cancel" variant="outline">{{ t(`Back to the app`) }}</Button>
    </AuthLayout>

    <AuthLayout
        v-else
        :title="t(`Connect :app?`, { app: app ?? '' })"
        :description="t(`It wants to work in the CMS as you.`)"
    >
        <p v-if="registered" class="flex items-center gap-1.5 text-xs text-muted-foreground">
            <Icon name="lucide:badge-check" class="shrink-0" />
            {{ t(`Registered by this site's staff.`) }}
        </p>

        <ul class="grid gap-3 text-sm">
            <li v-for="scope in consent?.scopes.filter((scope) => !scope.optional)" :key="scope.key" class="flex gap-2">
                <Icon name="lucide:check" class="mt-0.5 shrink-0" />
                {{ t(scope.title) }}
            </li>
        </ul>

        <Label v-for="scope in consent?.scopes.filter((scope) => scope.optional)" :key="scope.key" class="font-normal">
            <Checkbox
                :model-value="allowed.includes(scope.key)"
                @update:model-value="(on: boolean | 'indeterminate') => toggle(scope.key, on)"
            />
            {{ t(scope.title) }}
        </Label>

        <Alert>
            <Icon name="lucide:shield-alert" />
            <AlertDescription>
                {{ t(`Only connect apps you trust. You return to :place afterwards.`, { place: returnsTo ?? '' }) }}
                {{ t(consent?.disconnectAt ?? '') }}
            </AlertDescription>
        </Alert>

        <div class="flex gap-2">
            <Button class="flex-1" :disabled="processing" @click="answer(true)">{{ t(`Connect`) }}</Button>
            <Button class="flex-1" variant="outline" :disabled="processing" @click="answer(false)">
                {{ t(`Cancel`) }}
            </Button>
        </div>
    </AuthLayout>
</template>
