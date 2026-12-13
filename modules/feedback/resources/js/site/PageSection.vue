<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import { onMounted, reactive, ref } from 'vue';
import HoneypotFields from '@/site/components/HoneypotFields.vue';
import InputError from '@/site/components/InputError.vue';
import TurnstileWidget from '@/site/components/TurnstileWidget.vue';
import { Button } from '@/site/components/ui/button';
import { Label } from '@/site/components/ui/label';
import { useI18n } from '@/shared/i18n';
import { usePublicRealtime } from '@/shared/realtime';
import type { Honeypot, Poll, PollResults } from '@/shared/types';

// "Was this helpful?" under the page, and a form with results in each poll block of its body, from
// the feedback module's `page_section` (modules/feedback/src/lib.rs). What this visitor already
// sent, and the results they may see, come from `site::state`; a vote anywhere reloads them.
const props = defineProps<{
    data: { pageId: number; asks: boolean; polls: Poll[]; honeypot: Honeypot; turnstile: string | null };
}>();

type PollState = { mine: number[] | null; results: PollResults | null };

const { t } = useI18n();
const answered = ref(false);
const states = reactive<Record<string, PollState>>({});
const picked = reactive<Record<string, number[]>>({});
const errors = reactive<Record<string, string | undefined>>({});
const voting = ref<string | null>(null);
// Each poll's block in the body, matched by order.
const targets = ref<HTMLElement[]>([]);
const captcha = ref<InstanceType<typeof TurnstileWidget>>();

const base = `/feedback/pages/${props.data.pageId}`;

async function load(): Promise<void> {
    const response = await fetch(base, { headers: { accept: 'application/json' } });
    if (!response.ok) return;
    const state = (await response.json()) as { answered: boolean; polls: ({ key: string } & PollState)[] };
    answered.value = state.answered;
    for (const poll of state.polls) {
        states[poll.key] = { mine: poll.mine, results: poll.results };
    }
}

onMounted(() => {
    const blocks = Array.from(document.querySelectorAll<HTMLElement>('.feedback-poll'));
    targets.value = blocks.slice(0, props.data.polls.length);
    for (const block of targets.value) block.classList.add('feedback-poll-live');
    for (const poll of props.data.polls) picked[poll.key] = [];
    void load();
});

let pending: ReturnType<typeof setTimeout> | undefined;
usePublicRealtime(`feedback.${props.data.pageId}`, 'PollVoted', () => {
    clearTimeout(pending);
    pending = setTimeout(() => void load(), 300);
});

function toggle(poll: Poll, choice: number): void {
    const chosen = picked[poll.key] ?? [];
    if (!poll.multiple) {
        picked[poll.key] = [choice];
    } else {
        picked[poll.key] = chosen.includes(choice) ? chosen.filter((c) => c !== choice) : [...chosen, choice];
    }
}

function vote(poll: Poll): void {
    errors[poll.key] = undefined;
    router.post(
        `${base}/polls/${poll.key}/votes`,
        { choices: picked[poll.key] ?? [] },
        {
            preserveScroll: true,
            preserveState: true,
            onStart: () => (voting.value = poll.key),
            onFinish: () => (voting.value = null),
            onError: (problems) => (errors[poll.key] = problems.choices),
            onSuccess: () => void load(),
        },
    );
}

function share(results: PollResults, choice: number): number {
    return results.voters ? Math.round(((results.counts[choice] ?? 0) / results.voters) * 100) : 0;
}

const form = useForm({
    helpful: null as boolean | null,
    comment: '',
    website: '',
    form_token: props.data.honeypot.token,
    captcha: '',
});

function send(): void {
    form.post(`${base}/answers`, {
        preserveScroll: true,
        preserveState: true,
        onSuccess: () => (answered.value = true),
        onFinish: () => captcha.value?.reset(),
    });
}
</script>

<template>
    <template v-for="(poll, index) in data.polls" :key="poll.key">
        <Teleport v-if="targets[index]" :to="targets[index]">
            <form class="grid gap-3" @submit.prevent="vote(poll)">
                <fieldset v-if="!states[poll.key]?.mine" class="grid gap-2">
                    <legend class="sr-only">{{ poll.question }}</legend>
                    <label v-for="(choice, at) in poll.choices" :key="at" class="flex items-center gap-2">
                        <input
                            :type="poll.multiple ? 'checkbox' : 'radio'"
                            :name="`poll-${poll.key}`"
                            :checked="picked[poll.key]?.includes(at)"
                            class="size-4 accent-primary"
                            @change="toggle(poll, at)"
                        />
                        {{ choice }}
                    </label>
                    <div>
                        <Button type="submit" size="sm" :disabled="!picked[poll.key]?.length || voting === poll.key">
                            {{ t('Vote') }}
                        </Button>
                    </div>
                    <InputError :message="errors[poll.key]" />
                </fieldset>

                <ul v-if="states[poll.key]?.results" class="grid gap-2" :aria-label="t('Results')">
                    <li v-for="(choice, at) in poll.choices" :key="at" class="grid gap-1">
                        <div class="flex justify-between gap-2 text-sm">
                            <span>
                                {{ choice }}
                                <span v-if="states[poll.key]?.mine?.includes(at)" class="text-muted-foreground">
                                    · {{ t('your vote') }}
                                </span>
                            </span>
                            <span class="tabular-nums text-muted-foreground">
                                {{ share(states[poll.key]!.results!, at) }}%
                            </span>
                        </div>
                        <div class="h-2 overflow-hidden rounded-full bg-muted" aria-hidden="true">
                            <div
                                class="h-full rounded-full bg-primary transition-[width] duration-500"
                                :style="{ width: `${share(states[poll.key]!.results!, at)}%` }"
                            />
                        </div>
                    </li>
                    <li class="text-sm text-muted-foreground">
                        {{ t('Votes: :count', { count: String(states[poll.key]!.results!.voters) }) }}
                    </li>
                </ul>
                <p v-else-if="states[poll.key]?.mine" class="text-sm text-muted-foreground">
                    {{ t('Thanks for voting. The results are for the site’s team.') }}
                </p>
            </form>
        </Teleport>
    </template>

    <section v-if="data.asks" class="mt-12 border-t pt-8" aria-labelledby="feedback-heading">
        <p v-if="answered" class="text-muted-foreground" role="status">{{ t('Thanks for telling us.') }}</p>
        <form v-else class="relative grid max-w-xl gap-4" novalidate @submit.prevent="send">
            <h2 id="feedback-heading" class="text-lg font-semibold">{{ t('Was this page helpful?') }}</h2>
            <HoneypotFields v-model:trap="form.website" :field="data.honeypot.field" />
            <div class="flex gap-2">
                <Button
                    type="button"
                    :variant="form.helpful === true ? 'default' : 'outline'"
                    :aria-pressed="form.helpful === true"
                    @click="form.helpful = true"
                >
                    {{ t('Yes') }}
                </Button>
                <Button
                    type="button"
                    :variant="form.helpful === false ? 'default' : 'outline'"
                    :aria-pressed="form.helpful === false"
                    @click="form.helpful = false"
                >
                    {{ t('No') }}
                </Button>
            </div>
            <InputError :message="form.errors.helpful" />

            <template v-if="form.helpful !== null">
                <div class="grid gap-2">
                    <Label for="feedback-comment">
                        {{ form.helpful ? t('Anything to add? (optional)') : t('What was missing? (optional)') }}
                    </Label>
                    <textarea
                        id="feedback-comment"
                        v-model="form.comment"
                        rows="3"
                        maxlength="2000"
                        class="w-full rounded-md border border-input bg-transparent px-3 py-2 text-base shadow-xs outline-none focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50 aria-invalid:border-destructive md:text-sm"
                        :aria-invalid="Boolean(form.errors.comment)"
                    />
                    <InputError :message="form.errors.comment" />
                </div>
                <div v-if="data.turnstile && form.comment.trim()" class="grid gap-2">
                    <TurnstileWidget ref="captcha" v-model="form.captcha" :site-key="data.turnstile" />
                    <InputError :message="form.errors.captcha" />
                </div>
                <div>
                    <Button type="submit" :disabled="form.processing">{{ t('Send') }}</Button>
                    <InputError :message="form.errors.form_token" class="mt-2" />
                </div>
            </template>
        </form>
    </section>
</template>
