<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import HoneypotFields from '@/site/components/HoneypotFields.vue';
import InputError from '@/site/components/InputError.vue';
import { Button } from '@/site/components/ui/button';
import { Input } from '@/site/components/ui/input';
import { Label } from '@/site/components/ui/label';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { Honeypot } from '@/shared/types';
import { day, when } from './when';

// Under an event's page, from the events module's `page_section` (modules/events/src/pages.rs):
// its next dates in its own time zone, links to add it to a calendar, and the sign-up form.
const props = defineProps<{
    data: {
        id: number;
        dates: { starts: string; ends: string }[];
        past: boolean;
        allDay: boolean;
        timeZone: string;
        repeats: 'weekly' | 'monthly' | null;
        until: string | null;
        place: string | null;
        online: string | null;
        capacity: number | null;
        calendar: { google: string; outlook: string; ics: string } | null;
        signUp: { dates: { starts: string; left: number | null }[]; honeypot: Honeypot } | null;
    };
}>();

const { t, locale } = useI18n();
const sent = ref(false);

const repeat = computed(() => {
    const until = props.data.until ? day(props.data.until, locale.value, { dateStyle: 'long' }) : '';
    if (props.data.repeats === 'weekly') return until ? t('Every week until :date', { date: until }) : t('Every week');
    if (props.data.repeats === 'monthly')
        return until ? t('Every month until :date', { date: until }) : t('Every month');
    return '';
});

const form = useForm({
    event: props.data.id,
    starts: props.data.signUp?.dates[0]?.starts ?? '',
    name: '',
    email: '',
    website: '',
    form_token: props.data.signUp?.honeypot.token ?? '',
});

const chosen = computed(() => props.data.signUp?.dates.find((date) => date.starts === form.starts));
const full = computed(() => chosen.value?.left === 0);

function option(date: { starts: string; left: number | null }): string {
    const text = when(
        { starts: date.starts, ends: props.data.dates.find((d) => d.starts === date.starts)?.ends ?? date.starts },
        props.data.allDay,
        props.data.timeZone,
        locale.value,
    );
    if (date.left === null) return text;
    if (date.left === 0) return `${text} · ${t('full: waiting list')}`;
    return `${text} · ${t(':count places left', { count: String(date.left) })}`;
}

function send(): void {
    form.post(route('events.sign_ups.store'), {
        preserveScroll: true,
        onSuccess: () => {
            sent.value = true;
            form.reset('name', 'email');
        },
    });
}
</script>

<template>
    <section class="mt-10 grid gap-6 rounded-lg border p-6" aria-labelledby="event-when">
        <div>
            <h2 id="event-when" class="mb-2 text-xl font-semibold">{{ t('When') }}</h2>
            <p v-if="data.past" class="text-muted-foreground">{{ t('This event has ended.') }}</p>
            <template v-else>
                <p class="font-medium">
                    <time :datetime="data.dates[0].starts">{{
                        when(data.dates[0], data.allDay, data.timeZone, locale)
                    }}</time>
                </p>
                <p v-if="repeat" class="text-sm">{{ repeat }}</p>
                <details v-if="data.dates.length > 1" class="mt-2 text-sm">
                    <summary class="cursor-pointer text-muted-foreground">{{ t('Next dates') }}</summary>
                    <ul class="mt-2 grid gap-1">
                        <li v-for="date in data.dates.slice(1)" :key="date.starts">
                            <time :datetime="date.starts">{{ when(date, data.allDay, data.timeZone, locale) }}</time>
                        </li>
                    </ul>
                </details>
                <p v-if="!data.allDay" class="mt-2 text-xs text-muted-foreground">
                    {{ t('Times are in :zone.', { zone: data.timeZone.replaceAll('_', ' ') }) }}
                </p>
            </template>
        </div>

        <div v-if="data.place || data.online" class="text-sm">
            <h2 class="mb-1 text-xl font-semibold">{{ t('Where') }}</h2>
            <p v-if="data.place">{{ data.place }}</p>
            <p v-if="data.online">
                <a :href="data.online" rel="noopener" class="text-primary underline-offset-4 hover:underline">{{
                    t('Join online')
                }}</a>
            </p>
        </div>

        <div v-if="data.calendar" class="text-sm">
            <h2 class="mb-2 text-xl font-semibold">{{ t('Add to calendar') }}</h2>
            <p class="flex flex-wrap gap-2">
                <a
                    :href="data.calendar.google"
                    target="_blank"
                    rel="noopener"
                    class="rounded-md border px-3 py-1.5 hover:bg-muted"
                    >Google</a
                >
                <a
                    :href="data.calendar.outlook"
                    target="_blank"
                    rel="noopener"
                    class="rounded-md border px-3 py-1.5 hover:bg-muted"
                    >Outlook</a
                >
                <a :href="data.calendar.ics" class="rounded-md border px-3 py-1.5 hover:bg-muted">{{
                    t('Apple and others (.ics)')
                }}</a>
            </p>
        </div>

        <div v-if="data.signUp">
            <h2 class="mb-2 text-xl font-semibold">{{ t('Sign up') }}</h2>
            <p v-if="sent" class="max-w-xl rounded-md border p-4" role="status">
                {{ t('Thanks. We’ve emailed you whether you have a place or are on the waiting list.') }}
            </p>
            <form v-else class="relative grid max-w-xl gap-4" novalidate @submit.prevent="send">
                <HoneypotFields v-model:trap="form.website" :field="data.signUp.honeypot.field" />
                <div v-if="data.signUp.dates.length > 1" class="grid gap-2">
                    <Label for="event-date">{{ t('Date') }}</Label>
                    <select
                        id="event-date"
                        v-model="form.starts"
                        class="w-full rounded-md border border-input bg-transparent px-3 py-2 text-base shadow-xs md:text-sm"
                        :aria-invalid="Boolean(form.errors.starts)"
                    >
                        <option v-for="date in data.signUp.dates" :key="date.starts" :value="date.starts">
                            {{ option(date) }}
                        </option>
                    </select>
                </div>
                <p v-else-if="chosen && chosen.left !== null" class="text-sm text-muted-foreground">
                    {{
                        full
                            ? t('It’s full: you can join the waiting list.')
                            : t(':count places left', { count: String(chosen.left) })
                    }}
                </p>
                <InputError :message="form.errors.starts" />
                <div class="grid gap-2">
                    <Label for="event-name">{{ t('Name') }}</Label>
                    <Input
                        id="event-name"
                        v-model="form.name"
                        autocomplete="name"
                        maxlength="120"
                        :aria-invalid="Boolean(form.errors.name)"
                    />
                    <InputError :message="form.errors.name" />
                </div>
                <div class="grid gap-2">
                    <Label for="event-email">{{ t('Email') }}</Label>
                    <Input
                        id="event-email"
                        v-model="form.email"
                        type="email"
                        autocomplete="email"
                        maxlength="255"
                        :aria-invalid="Boolean(form.errors.email)"
                    />
                    <InputError :message="form.errors.email" />
                </div>
                <InputError :message="form.errors.form_token" />
                <div>
                    <Button type="submit" :disabled="form.processing">
                        {{ full ? t('Join the waiting list') : t('Sign up') }}
                    </Button>
                </div>
            </form>
        </div>
    </section>
</template>
