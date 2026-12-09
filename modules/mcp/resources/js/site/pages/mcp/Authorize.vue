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

// What the app sent; posted back unchanged with the answer.
const props = defineProps<{
    app?: string;
    returnsTo?: string;
    wantsWrite?: boolean;
    request?: Record<string, string | null>;
    problem: string | null;
    cancel: string | null;
}>();

const { t } = useI18n();
// Reading only unless the person ticks the box: a click on Connect never grants changes by itself.
const write = ref(false);
const processing = ref(false);

function answer(approve: boolean): void {
    processing.value = true;
    router.post(
        '/oauth/authorize',
        { ...props.request, approve, write: write.value },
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
        <ul class="grid gap-3 text-sm">
            <li class="flex gap-2">
                <Icon name="lucide:eye" class="mt-0.5 shrink-0" />
                {{ t(`See what you can see in the admin: content, media, menus, settings and more.`) }}
            </li>
            <li v-if="wantsWrite" class="flex gap-2">
                <Icon name="lucide:pencil" class="mt-0.5 shrink-0" />
                {{ t(`Make changes you could make, recorded in the audit log as yours.`) }}
            </li>
        </ul>

        <Label v-if="wantsWrite" class="font-normal">
            <Checkbox v-model="write" />
            {{ t(`Allow changes (otherwise it may only read)`) }}
        </Label>

        <Alert>
            <Icon name="lucide:shield-alert" />
            <AlertDescription>
                {{ t(`Only connect apps you trust. You return to :place afterwards.`, { place: returnsTo ?? '' }) }}
                {{ t(`You can disconnect it any time under Settings → AI assistants.`) }}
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
