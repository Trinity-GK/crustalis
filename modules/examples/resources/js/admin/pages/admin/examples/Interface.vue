<script setup lang="ts">
import { ref } from 'vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import ExampleSource from '../../../components/ExampleSource.vue';
import ClientOnly from '@/shared/components/ClientOnly.vue';
import LocalTime from '@/shared/components/LocalTime.vue';
import { formatDate, useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import Placeholders from '@/shared/components/Placeholders.vue';

const { t, locale } = useI18n();

const loadedAt = new Date().toISOString();
const width = ref(typeof window === 'undefined' ? 0 : window.innerWidth);
const pressed = ref(0);
</script>

<template>
    <!-- The header title and buttons come from the page, though the persistent layout owns the header. -->
    <PageMeta title="Example: interface building blocks" />
    <PageActions>
        <UButton
            icon="i-lucide-sparkles"
            color="neutral"
            variant="outline"
            label="A header button"
            @click="pressed++"
        />
    </PageActions>

    <div class="grid max-w-4xl gap-4 md:grid-cols-2">
        <UCard>
            <p class="mb-1 font-medium">PageMeta and PageActions</p>
            <p class="text-sm text-muted">
                This page set the header's title and its button (pressed {{ pressed }} times) without owning the layout.
                The sidebar stays mounted between pages: it's a persistent layout chosen by page name in
                <code>admin/app.ts</code>.
            </p>
        </UCard>

        <UCard>
            <p class="mb-1 font-medium">ClientOnly and LocalTime</p>
            <p class="text-sm text-muted">
                Loaded at <LocalTime :value="loadedAt" :options="{ timeStyle: 'medium' }" />, in your time zone. On a
                server-rendered page the fallback (UTC) shows first, then the browser swaps in local time. Either way
                it's a <code>&lt;time datetime&gt;</code> element, and with <code>utc</code> (for dates without a time
                of day) the text is the same everywhere:
                <LocalTime :value="loadedAt" :options="{ dateStyle: 'long' }" utc />.
            </p>
            <p class="mt-2 text-sm text-muted">
                Window width:
                <ClientOnly>
                    {{ width }}px
                    <template #fallback>unknown on the server</template>
                </ClientOnly>
            </p>
        </UCard>

        <UCard>
            <p class="mb-1 font-medium">Translations</p>
            <ul class="space-y-1 text-sm text-muted">
                <li><code>t('Pages')</code> → {{ t('Pages') }}</li>
                <li>
                    <code>t('Edit: :title', { title: 'Welcome' })</code> → {{ t('Edit: :title', { title: 'Welcome' }) }}
                </li>
                <li>
                    <code>formatDate(...)</code> → {{ formatDate(loadedAt, locale) }} (for attributes; show dates with
                    LocalTime)
                </li>
                <li>
                    <code>&lt;Placeholders :text="t('Last checked :when.')"&gt;</code> →
                    <Placeholders :text="t('Last checked :when.')">
                        <template #when><LocalTime :value="loadedAt" /></template>
                    </Placeholders>
                </li>
            </ul>
            <p class="mt-2 text-sm text-muted">Switch the language in the header to see them change.</p>
        </UCard>

        <UCard>
            <p class="mb-1 font-medium">Typed routes</p>
            <ul class="space-y-1 text-sm text-muted">
                <li>
                    <code>route('pages.admin.pages.edit', { page: 3 })</code> →
                    <code>{{ route('pages.admin.pages.edit', { page: 3 }) }}</code>
                </li>
                <li><code>route('examples.admin.index')</code> → <code>{{ route('examples.admin.index') }}</code></li>
            </ul>
            <p class="mt-2 text-sm text-muted">
                A mistyped name or missing parameter fails <code>npm run types:check</code>. Links in the admin prefetch
                on hover, and pages cross-fade with the View Transitions API.
            </p>
        </UCard>
    </div>

    <ExampleSource
        :files="[
            'resources/js/admin/components/PageMeta.vue, PageActions.vue',
            'resources/js/admin/app.ts                    (persistent layouts, prefetch on hover, transitions)',
            'resources/js/shared/components/ClientOnly.vue, LocalTime.vue, Placeholders.vue',
            'resources/js/shared/i18n.ts, resources/lang/<locale>/admin.json',
            'modules/examples/resources/js/admin/pages/admin/examples/Interface.vue',
        ]"
    />
</template>
