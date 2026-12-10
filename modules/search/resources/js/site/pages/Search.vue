<script setup lang="ts">
import Icon from '@/shared/components/Icon.vue';
import { Link, router } from '@inertiajs/vue3';
import { ref } from 'vue';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { Button } from '@/site/components/ui/button';
import { Input } from '@/site/components/ui/input';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { SearchResult } from '@/shared/types';

const props = defineProps<{ q: string; results: SearchResult[] }>();

const { t } = useI18n();
const terms = ref(props.q);

function search(): void {
    router.get(route('search.site.index'), { q: terms.value.trim() }, { preserveState: true });
}

// The snippet split around each match, so matches are highlighted without v-html.
function parts(text: string): { text: string; match: boolean }[] {
    const needle = props.q.trim().toLowerCase();
    if (!needle) return [{ text, match: false }];

    const out: { text: string; match: boolean }[] = [];
    const lower = text.toLowerCase();
    let from = 0;
    for (let at = lower.indexOf(needle); at !== -1; at = lower.indexOf(needle, from)) {
        if (at > from) out.push({ text: text.slice(from, at), match: false });
        out.push({ text: text.slice(at, at + needle.length), match: true });
        from = at + needle.length;
    }
    if (from < text.length) out.push({ text: text.slice(from), match: false });
    return out;
}
</script>

<template>
    <SiteLayout :title="t('Search')" noindex>
        <h1 class="mb-6 text-3xl font-semibold tracking-tight">{{ t('Search') }}</h1>

        <form role="search" class="mb-8 flex max-w-xl gap-2" @submit.prevent="search">
            <Input
                v-model="terms"
                type="search"
                name="q"
                maxlength="100"
                :placeholder="t('Search the site')"
                :aria-label="t('Search the site')"
                autofocus
            />
            <Button type="submit">
                <Icon name="lucide:search" class="size-4" />
                {{ t('Search') }}
            </Button>
        </form>

        <template v-if="q.length >= 2">
            <p class="mb-6 text-sm text-muted-foreground">
                {{
                    results.length === 1
                        ? t('1 result for “:q”', { q })
                        : results.length
                          ? t(':count results for “:q”', { count: String(results.length), q })
                          : t('No pages match “:q”.', { q })
                }}
            </p>

            <ol class="max-w-2xl space-y-6">
                <li v-for="result in results" :key="result.url">
                    <Link prefetch :href="result.url" class="text-lg font-medium underline-offset-4 hover:underline">
                        {{ result.title }}
                    </Link>
                    <p class="mt-1 text-sm text-muted-foreground">
                        <template v-for="(part, index) in parts(result.snippet)" :key="index">
                            <mark v-if="part.match" class="rounded-sm bg-primary/15 px-0.5 text-foreground">{{
                                part.text
                            }}</mark>
                            <template v-else>{{ part.text }}</template>
                        </template>
                    </p>
                </li>
            </ol>
        </template>
        <p v-else-if="q.length" class="text-sm text-muted-foreground">{{ t('Type at least two characters.') }}</p>
    </SiteLayout>
</template>
