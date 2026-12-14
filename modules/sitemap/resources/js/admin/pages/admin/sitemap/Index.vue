<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import { useI18n } from '@/shared/i18n';
import type { SitemapChoices, SitemapGroup, SitemapPage } from '@/shared/types';

// Server side: modules/sitemap/src/admin.rs. Every module lists its own public pages; this screen
// only keeps what's left out and what's added.
const props = defineProps<{
    groups: SitemapGroup[];
    choices: SitemapChoices;
    addresses: number;
    largest: number;
    sitemapUrl: string;
}>();

const { t, locale } = useI18n();

const number = (value: number): string => new Intl.NumberFormat(locale.value).format(value);

const form = useForm('put', '/admin/sitemap', {
    left_out: [...props.choices.leftOut],
    groups_left_out: [...props.choices.groupsLeftOut],
    extra: props.choices.extra.join('\n'),
});

useUnsavedChanges(form);

const leftOut = computed(() => new Set(form.left_out));
const groupsLeftOut = computed(() => new Set(form.groups_left_out));

function toggle(list: 'left_out' | 'groups_left_out', id: string, listed: boolean): void {
    form[list] = listed ? form[list].filter((entry) => entry !== id) : [...form[list], id];
}

const search = ref('');

function matches(page: SitemapPage): boolean {
    const query = search.value.trim().toLowerCase();
    return query === '' || page.title.toLowerCase().includes(query) || page.path.toLowerCase().includes(query);
}

// Long groups show their first pages until opened in full.
const SHOWN = 50;
const opened = ref(new Set<string>());

function shown(group: SitemapGroup): SitemapPage[] {
    const pages = group.pages.filter(matches);
    return opened.value.has(group.id) || search.value.trim() !== '' ? pages : pages.slice(0, SHOWN);
}

function listedIn(group: SitemapGroup): number {
    if (groupsLeftOut.value.has(group.id)) return 0;
    return group.pages.filter((page) => !leftOut.value.has(page.id)).length;
}

const visibleGroups = computed(() => props.groups.filter((group) => group.pages.some(matches)));

function save(): void {
    form.transform((data) => ({
        ...data,
        extra: data.extra
            .split('\n')
            .map((line) => line.trim())
            .filter(Boolean),
    }));
    form.submit({
        preserveScroll: true,
        // Shows the addresses as they were saved: sorted, without repeats.
        onSuccess: () => {
            form.extra = props.choices.extra.join('\n');
            form.left_out = [...props.choices.leftOut];
            form.groups_left_out = [...props.choices.groupsLeftOut];
            form.defaults();
        },
    });
}

const extraExample = '/about';
</script>

<template>
    <PageMeta :title="t('Sitemap')" />

    <p class="mb-2 max-w-3xl text-sm text-muted">
        {{
            t(
                'Search engines read the sitemap to find the site’s pages. Every module lists the pages it serves to visitors; new ones are listed until you leave them out.',
            )
        }}
    </p>
    <p class="mb-6 text-sm">
        <a :href="sitemapUrl" target="_blank" rel="noopener" class="font-mono text-primary underline">{{
            sitemapUrl
        }}</a>
        <span class="ms-2 text-muted">
            {{
                t(':count addresses listed (search engines read up to :largest).', {
                    count: number(addresses),
                    largest: number(largest),
                })
            }}
        </span>
    </p>

    <form class="max-w-4xl space-y-6" @submit.prevent="save">
        <UInput
            v-model="search"
            icon="i-lucide-search"
            :placeholder="t('Find a page by title or address')"
            class="w-full max-w-md"
        />

        <p v-if="groups.length === 0" class="text-sm text-muted">
            {{ t('No module lists any public pages yet.') }}
        </p>

        <section
            v-for="group in visibleGroups"
            :key="group.id"
            class="rounded-lg border border-default"
            :data-group="group.id"
        >
            <header class="flex flex-wrap items-center justify-between gap-3 border-b border-default px-4 py-3">
                <div>
                    <h2 class="text-base font-semibold">{{ t(group.name) }}</h2>
                    <p class="text-xs text-muted">
                        {{ t(':listed of :count listed', { listed: listedIn(group), count: group.pages.length }) }}
                        · <span class="font-mono">{{ group.module }}</span>
                    </p>
                </div>
                <USwitch
                    :model-value="!groupsLeftOut.has(group.id)"
                    :label="t('List this group and its new pages')"
                    :aria-label="t('List the :group group and its new pages', { group: t(group.name) })"
                    @update:model-value="(on: boolean) => toggle('groups_left_out', group.id, on)"
                />
            </header>

            <ul class="divide-y divide-default" :class="{ 'opacity-50': groupsLeftOut.has(group.id) }">
                <li v-for="page in shown(group)" :key="page.id" class="flex items-center gap-3 px-4 py-2">
                    <UCheckbox
                        :model-value="!leftOut.has(page.id)"
                        :disabled="groupsLeftOut.has(group.id)"
                        :aria-label="t('List :title', { title: page.title })"
                        @update:model-value="
                            (on: boolean | 'indeterminate') => toggle('left_out', page.id, on === true)
                        "
                    />
                    <div class="min-w-0 flex-1">
                        <p class="truncate text-sm">{{ page.title }}</p>
                        <p class="truncate font-mono text-xs text-muted">{{ page.path }}</p>
                    </div>
                    <UBadge
                        v-for="locale in page.languages"
                        :key="locale"
                        :label="locale"
                        color="neutral"
                        variant="subtle"
                        size="sm"
                    />
                </li>
            </ul>

            <div
                v-if="!opened.has(group.id) && search.trim() === '' && group.pages.length > SHOWN"
                class="border-t border-default px-4 py-2"
            >
                <UButton
                    variant="link"
                    size="sm"
                    :label="t('Show all :count', { count: group.pages.length })"
                    @click="opened = new Set([...opened, group.id])"
                />
            </div>
        </section>

        <UFormField
            :label="t('Addresses to add')"
            name="extra"
            :help="t('One address on this site per line, for pages no module lists.')"
            :error="form.errors.extra"
        >
            <UTextarea v-model="form.extra" :rows="4" :placeholder="extraExample" class="w-full font-mono" />
        </UFormField>

        <div class="sticky bottom-0 bg-default py-3">
            <UButton type="submit" :label="t('Save')" :loading="form.processing" :disabled="!form.isDirty" />
        </div>
    </form>
</template>
