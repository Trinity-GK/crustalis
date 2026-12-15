<script setup lang="ts">
// A content type's own fields on its page (src/http/handlers/pages.rs, `shown_fields`): the short
// ones as a line of facts under the title, the long ones (text, Markdown, files, links to other
// items, groups) as sections after the body. A group's entries are drawn by this same component,
// `nested`. Markdown arrives as HTML sanitized on the server.
import { Link } from '@inertiajs/vue3';
import { computed, defineAsyncComponent } from 'vue';
import { fields as moduleViews } from 'virtual:cms-modules/site';
import Image from '@modules/media/resources/js/shared/Image.vue';
import { formatDate, useI18n } from '@/shared/i18n';
import type { PageCrumb, ShownField, ShownFile } from '@/shared/types';
import LocalTime from '@/shared/components/LocalTime.vue';
import OpeningHours, { type ShownHours } from './OpeningHours.vue';
import ShownAddress, { type ShownAddressValue } from './ShownAddress.vue';

const props = defineProps<{ fields: ShownField[]; place: 'header' | 'body'; nested?: boolean }>();

const { t, locale } = useI18n();

const LONG = ['long_text', 'markdown', 'media', 'reference', 'group', 'location', 'address', 'hours'];

// A module's way of showing a kind (`fields/<kind>.vue`), such as the maps module's map of a place.
const views = Object.fromEntries(Object.entries(moduleViews).map(([kind, load]) => [kind, defineAsyncComponent(load)]));
const shown = computed(() => props.fields.filter((field) => LONG.includes(field.kind) === (props.place === 'body')));

function short(field: ShownField): string {
    if (field.kind === 'toggle') return t('Yes');
    if (field.kind === 'money') {
        const { amount, currency, digits } = field.value as { amount: number; currency: string; digits: number };
        return new Intl.NumberFormat(locale.value, {
            style: 'currency',
            currency,
            minimumFractionDigits: digits,
        }).format(amount / 10 ** digits);
    }
    if (field.kind === 'number') return Number(field.value).toLocaleString(locale.value);
    return String(field.value);
}

const files = (field: ShownField) => field.value as ShownFile[];
const items = (field: ShownField) => field.value as PageCrumb[];
const entries = (field: ShownField) => field.value as ShownField[][];
const placeOf = (field: ShownField) => field.value as { name?: string; address?: string; lat: number; lng: number };
const phoneOf = (field: ShownField) => field.value as { number: string; text: string };
</script>

<template>
    <dl
        v-if="place === 'header' && shown.length"
        class="flex flex-wrap gap-x-6 gap-y-1 text-sm text-muted-foreground"
        :class="{ 'mt-4': !nested }"
    >
        <div v-for="field in shown" :key="field.key" class="flex items-center gap-1.5">
            <dt>{{ t(field.label) }}:</dt>
            <dd class="flex items-center gap-1.5 text-foreground">
                <span
                    v-if="field.kind === 'colour'"
                    class="inline-block size-3.5 rounded-full border"
                    :style="{ backgroundColor: String(field.value) }"
                />
                <a
                    v-if="field.kind === 'phone'"
                    :href="`tel:${phoneOf(field).number}`"
                    class="text-primary underline-offset-4 hover:underline"
                    >{{ phoneOf(field).text }}</a
                >
                <a
                    v-else-if="field.kind === 'link'"
                    :href="String(field.value)"
                    rel="noopener nofollow"
                    class="text-primary underline-offset-4 hover:underline"
                    >{{ String(field.value).replace(/^(https?:\/\/|mailto:)/, '') }}</a
                >
                <LocalTime
                    v-else-if="field.kind === 'date'"
                    :value="String(field.value)"
                    :options="{ dateStyle: 'long' }"
                    utc
                />
                <!-- A wall-clock time, shown as written wherever the reader is. -->
                <time v-else-if="field.kind === 'date_time'" :datetime="String(field.value)">{{
                    formatDate(`${field.value}:00Z`, locale, { dateStyle: 'long', timeStyle: 'short' })
                }}</time>
                <template v-else>{{ short(field) }}</template>
            </dd>
        </div>
    </dl>
    <template v-else-if="place === 'body'">
        <section v-for="field in shown" :key="field.key" :class="nested ? 'mt-3' : 'mt-10'">
            <component :is="nested ? 'h3' : 'h2'" class="mb-3 font-semibold" :class="nested ? 'text-sm' : 'text-lg'">{{
                t(field.label)
            }}</component>
            <component :is="views[field.kind]" v-if="views[field.kind]" :field />
            <p v-else-if="field.kind === 'long_text'" class="whitespace-pre-line">{{ field.value }}</p>
            <ShownAddress v-else-if="field.kind === 'address'" :address="field.value as ShownAddressValue" />
            <OpeningHours v-else-if="field.kind === 'hours'" :hours="field.value as ShownHours" />
            <address v-else-if="field.kind === 'location'" class="not-italic">
                <span v-if="placeOf(field).name" class="block font-medium">{{ placeOf(field).name }}</span>
                <span v-if="placeOf(field).address" class="block whitespace-pre-line">{{
                    placeOf(field).address
                }}</span>
            </address>
            <!-- Rendered from Markdown and allowlist-sanitized on the server (src/support/markdown.rs). -->
            <!-- eslint-disable-next-line vue/no-v-html -->
            <div
                v-else-if="field.kind === 'markdown'"
                class="prose prose-zinc max-w-none dark:prose-invert"
                v-html="field.value"
            />
            <ul v-else-if="field.kind === 'media'" class="grid grid-cols-2 gap-3 sm:grid-cols-3">
                <li v-for="file in files(field)" :key="file.url">
                    <Image
                        v-if="file.sources"
                        :sources="file.sources"
                        :alt="file.alt"
                        sizes="(min-width: 640px) 33vw, 50vw"
                        class="aspect-[4/3] w-full rounded-md object-cover"
                    />
                    <a v-else :href="file.url" class="text-primary underline-offset-4 hover:underline">{{
                        file.name
                    }}</a>
                </li>
            </ul>
            <ol v-else-if="field.kind === 'group'" class="space-y-3">
                <li v-for="(entry, index) in entries(field)" :key="index" class="rounded-md border p-3">
                    <TypeFields :fields="entry" place="header" nested />
                    <TypeFields :fields="entry" place="body" nested />
                </li>
            </ol>
            <ul v-else-if="field.kind === 'reference'" class="list-disc space-y-1 ps-5">
                <li v-for="item in items(field)" :key="item.url">
                    <Link prefetch :href="item.url" class="text-primary underline-offset-4 hover:underline">{{
                        item.title
                    }}</Link>
                </li>
            </ul>
        </section>
    </template>
</template>
