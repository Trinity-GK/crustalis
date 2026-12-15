<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { ManagedProfile, Paginated } from '@/shared/types';

// Members' public profiles on this site (modules/profiles/src/admin.rs).
const props = defineProps<{
    profiles: Paginated<ManagedProfile>;
    hidden: number;
    filters: { search: string; status: string };
}>();

const { t } = useI18n();
const search = ref(props.filters.search);
const status = ref(props.filters.status === 'hidden' ? 'hidden' : 'all');

const tabs = computed(() => [
    { label: t('All'), value: 'all' },
    { label: `${t('Hidden')} (${props.hidden})`, value: 'hidden' },
]);

function load(): void {
    router.get(
        route('profiles.admin.index'),
        { search: search.value || undefined, status: status.value === 'hidden' ? 'hidden' : undefined },
        { preserveScroll: true, preserveState: true },
    );
}

function pageUrl(page: number): string {
    const query = new URLSearchParams({ page: String(page) });
    if (props.filters.search) query.set('search', props.filters.search);
    if (props.filters.status === 'hidden') query.set('status', 'hidden');
    return `${route('profiles.admin.index')}?${query}`;
}

const busy = ref<number | null>(null);

function setHidden(profile: ManagedProfile, hidden: boolean): void {
    router.put(
        route('profiles.admin.update', { profile: profile.id }),
        { hidden },
        { preserveScroll: true, onStart: () => (busy.value = profile.id), onFinish: () => (busy.value = null) },
    );
}
</script>

<template>
    <PageMeta :title="t('Profiles')" />
    <div class="mb-4 flex flex-wrap items-center gap-3">
        <UTabs v-model="status" :items="tabs" :content="false" class="w-full max-w-xs" @update:model-value="load" />
        <form class="flex gap-2" role="search" @submit.prevent="load">
            <UInput
                v-model="search"
                :placeholder="t('Handle or name')"
                :aria-label="t('Find a profile')"
                icon="i-lucide-search"
            />
            <UButton type="submit" :label="t('Find')" color="neutral" variant="outline" />
        </form>
    </div>

    <p v-if="!profiles.data.length" class="text-muted">
        {{ filters.search || status === 'hidden' ? t('Nothing here.') : t('No member has a profile yet.') }}
    </p>

    <div class="max-w-3xl space-y-3">
        <UCard v-for="profile in profiles.data" :key="profile.id">
            <div class="flex flex-wrap items-center gap-4">
                <UAvatar :src="profile.avatarUrl ?? undefined" :alt="profile.displayName" size="lg" />
                <div class="min-w-0 flex-1">
                    <p class="font-medium text-highlighted">
                        {{ profile.displayName }} <span class="text-muted">@{{ profile.handle }}</span>
                    </p>
                    <p class="text-sm text-muted">{{ profile.member }}</p>
                    <div class="mt-1 flex flex-wrap gap-2">
                        <UBadge v-if="profile.hidden" color="error" variant="subtle">{{ t('Hidden by staff') }}</UBadge>
                        <UBadge v-else-if="!profile.public" color="neutral" variant="subtle">{{
                            t('Turned off by its member')
                        }}</UBadge>
                        <ULink v-if="profile.url" :to="profile.url" target="_blank" class="text-sm">{{
                            t('See it on the site')
                        }}</ULink>
                    </div>
                </div>
                <UButton
                    v-if="profile.hidden"
                    :label="t('Show again')"
                    icon="i-lucide-eye"
                    color="neutral"
                    variant="outline"
                    size="sm"
                    :loading="busy === profile.id"
                    @click="setHidden(profile, false)"
                />
                <UButton
                    v-else
                    :label="t('Hide')"
                    icon="i-lucide-eye-off"
                    color="error"
                    variant="outline"
                    size="sm"
                    :loading="busy === profile.id"
                    @click="setHidden(profile, true)"
                />
            </div>
        </UCard>
    </div>

    <div v-if="profiles.last_page > 1" class="mt-4 flex justify-center">
        <UPagination :page="profiles.current_page" :total="profiles.total" :items-per-page="30" :to="pageUrl" />
    </div>
</template>
