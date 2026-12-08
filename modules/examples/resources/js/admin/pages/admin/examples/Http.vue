<script setup lang="ts">
import { useHttp } from '@inertiajs/vue3';
import { ref } from 'vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import ExampleSource from '../../../components/ExampleSource.vue';
import LocalTime from '@/shared/components/LocalTime.vue';
import { route } from '@/shared/routes';
import type { ServerClock } from '@/shared/types';

// useHttp is Inertia's typed fetch for data that isn't a page visit, like Nuxt's useFetch. The response
// type is generated from the Rust struct, and route() names are checked by `npm run types:check`.
const clock = useHttp<{ name: string }, ServerClock>('get', route('examples.admin.clock.show'), { name: '' });
const answer = ref<ServerClock | null>(null);

async function ask(): Promise<void> {
    answer.value = await clock.submit();
}
</script>

<template>
    <PageMeta title="Example: typed requests" />
    <div class="max-w-xl">
        <form class="flex items-start gap-3" @submit.prevent="ask">
            <UFormField name="name" :error="clock.errors.name" class="flex-1">
                <UInput v-model="clock.name" placeholder="Your name (optional)" class="w-full" />
            </UFormField>
            <UButton type="submit" icon="i-lucide-send" label="Ask the server" :loading="clock.processing" />
        </form>

        <UCard v-if="answer" class="mt-6">
            <p class="text-lg font-medium">{{ answer.greeting }}</p>
            <p class="mt-1 text-sm text-muted">
                Answered by the <code>{{ answer.role }}</code> service at
                <LocalTime :value="answer.now" :options="{ timeStyle: 'medium' }" />
            </p>
        </UCard>

        <ExampleSource
            :files="[
                'modules/examples/src/admin/clock.rs          (ClockQuery in, ServerClock out, #[derive(TS)])',
                'resources/js/shared/generated/ServerClock.ts (generated: npm run types:generate)',
                'resources/js/shared/routes.ts                (generated: npm run routes:generate)',
                'modules/examples/resources/js/admin/pages/admin/examples/Http.vue',
            ]"
        />
    </div>
</template>
