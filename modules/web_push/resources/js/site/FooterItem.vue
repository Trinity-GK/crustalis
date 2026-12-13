<script setup lang="ts">
// "New posts in your browser" at the foot of the site (modules/web_push/src/subscriptions.rs). It
// asks nothing until the visitor clicks it: then they choose every new post or only some tags, and
// the browser asks its own permission. Shown while the keys are set, staff offer new posts and the
// browser can take pushes.
import { router, usePage } from '@inertiajs/vue3';
import { computed, onMounted, ref } from 'vue';
import { Button } from '@/site/components/ui/button';
import { Checkbox } from '@/site/components/ui/checkbox';
import { Label } from '@/site/components/ui/label';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import { current, subscribe, supported } from '../push';

interface Offer {
    key: string;
    posts: boolean;
}
interface Choice {
    id: number;
    name: string;
}

const STORED = 'web-push:posts';

const page = usePage();
const { t } = useI18n();
const offer = computed(() => page.props.modules.web_push as Offer | undefined);
const available = ref(false);
const on = ref(false);
const open = ref(false);
const busy = ref(false);
const problem = ref('');
const tags = ref<Choice[]>([]);
const everything = ref(true);
const picked = ref<number[]>([]);

onMounted(async () => {
    available.value = supported();
    on.value = available.value && localStorage.getItem(STORED) === '1' && (await current()) !== null;
});

async function show(): Promise<void> {
    open.value = true;
    problem.value = '';
    if (tags.value.length) return;
    try {
        const response = await fetch(route('web_push.subscriptions.tags'), { headers: { accept: 'application/json' } });
        if (response.ok) tags.value = ((await response.json()) as { tags: Choice[] }).tags;
    } catch {
        // Every new post is still on offer.
    }
}

function toggle(id: number, checked: boolean | 'indeterminate'): void {
    picked.value = checked === true ? [...picked.value, id] : picked.value.filter((tag) => tag !== id);
}

async function start(): Promise<void> {
    if (!offer.value) return;
    busy.value = true;
    problem.value = '';
    try {
        const subscription = await subscribe(offer.value.key);
        if (!subscription) {
            problem.value = t(`Your browser said no. You can allow notifications for this site in its settings.`);
            return;
        }
        router.post(
            route('web_push.subscriptions.store'),
            { ...subscription, tags: everything.value ? [] : picked.value },
            {
                preserveScroll: true,
                preserveState: true,
                onSuccess: () => {
                    localStorage.setItem(STORED, '1');
                    on.value = true;
                    open.value = false;
                },
                onError: () => (problem.value = t(`This browser can’t get notifications from this site.`)),
                onFinish: () => (busy.value = false),
            },
        );
    } catch {
        problem.value = t(`This browser can’t get notifications from this site.`);
        busy.value = false;
    }
}

async function stop(): Promise<void> {
    const subscription = await current();
    localStorage.removeItem(STORED);
    on.value = false;
    open.value = false;
    if (!subscription) return;
    router.delete(route('web_push.subscriptions.destroy'), {
        data: { endpoint: subscription.endpoint },
        preserveScroll: true,
        preserveState: true,
    });
}
</script>

<template>
    <button
        v-if="offer?.posts && available"
        type="button"
        class="text-left hover:text-foreground"
        aria-haspopup="dialog"
        @click="show"
    >
        {{ on ? t('Notifications are on') : t('New posts in your browser') }}
    </button>
    <section
        v-if="open"
        role="dialog"
        aria-labelledby="web-push-title"
        class="fixed inset-x-4 bottom-4 z-50 mx-auto max-w-md rounded-lg border bg-background p-5 text-foreground shadow-lg"
    >
        <h2 id="web-push-title" class="font-semibold">{{ t('New posts in your browser') }}</h2>
        <p class="mt-1 text-sm text-muted-foreground">
            {{ t(`Get a notification when a post goes live, even with the site closed. You can stop any time.`) }}
        </p>

        <fieldset class="mt-4 space-y-2">
            <legend class="sr-only">{{ t('Which posts') }}</legend>
            <label class="flex items-center gap-2 text-sm">
                <input v-model="everything" type="radio" name="web-push-which" :value="true" />
                {{ t('Every new post') }}
            </label>
            <label v-if="tags.length" class="flex items-center gap-2 text-sm">
                <input v-model="everything" type="radio" name="web-push-which" :value="false" />
                {{ t('Only posts with these tags') }}
            </label>
            <div v-if="!everything" class="ms-6 grid max-h-48 gap-2 overflow-y-auto sm:grid-cols-2">
                <div v-for="tag in tags" :key="tag.id" class="flex items-center gap-2">
                    <Checkbox
                        :id="`web-push-tag-${tag.id}`"
                        :model-value="picked.includes(tag.id)"
                        @update:model-value="toggle(tag.id, $event)"
                    />
                    <Label :for="`web-push-tag-${tag.id}`">{{ tag.name }}</Label>
                </div>
            </div>
        </fieldset>

        <p v-if="problem" class="mt-3 text-sm text-destructive" role="alert">{{ problem }}</p>

        <div class="mt-5 flex flex-wrap justify-end gap-2">
            <Button v-if="on" variant="ghost" @click="stop">{{ t('Turn off') }}</Button>
            <Button variant="outline" @click="open = false">{{ t('Not now') }}</Button>
            <Button :disabled="busy || (!everything && !picked.length)" @click="start">
                {{ on ? t('Save') : t('Turn on') }}
            </Button>
        </div>
    </section>
</template>
