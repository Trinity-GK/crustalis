<script setup lang="ts">
import { computed } from 'vue';
import ReportButton from '@/site/components/ReportButton.vue';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import LocalTime from '@/shared/components/LocalTime.vue';
import { useI18n } from '@/shared/i18n';
import type { PublicProfile, PublicProfileSection } from '@/shared/types';

// Server side: modules/profiles/src/site.rs. Sections come from other modules (Module::profile_section),
// as plain text and paths on this site.
const props = defineProps<{
    profile: PublicProfile;
    sections: PublicProfileSection[];
    own: boolean;
    description: string | null;
    noindex: boolean;
}>();

const { t } = useI18n();

const initials = computed(() =>
    props.profile.displayName
        .split(/\s+/)
        .filter(Boolean)
        .slice(0, 2)
        .map((part) => part[0]?.toUpperCase())
        .join(''),
);

function host(url: string): string {
    try {
        return new URL(url).host;
    } catch {
        return url;
    }
}
</script>

<template>
    <SiteLayout :title="profile.displayName" :description="description" :noindex="noindex">
        <article class="max-w-2xl">
            <header class="mb-6 flex items-center gap-5">
                <!-- A plain img: the kit's AvatarImage sets an inline style the CSP refuses. -->
                <span
                    class="flex size-20 shrink-0 items-center justify-center overflow-hidden rounded-full bg-muted text-xl"
                >
                    <img v-if="profile.avatarUrl" :src="profile.avatarUrl" alt="" class="size-full object-cover" />
                    <span v-else aria-hidden="true">{{ initials }}</span>
                </span>
                <div>
                    <h1 class="text-3xl font-semibold tracking-tight">{{ profile.displayName }}</h1>
                    <p class="text-sm text-muted-foreground">
                        @{{ profile.handle }} · {{ t('Joined') }}
                        <LocalTime :value="profile.joinedAt" :options="{ year: 'numeric', month: 'long' }" utc />
                    </p>
                </div>
            </header>

            <p v-if="profile.bio" class="mb-6 whitespace-pre-line">{{ profile.bio }}</p>

            <ul v-if="profile.links.length" class="mb-8 flex flex-wrap gap-x-5 gap-y-2 text-sm">
                <li v-for="link in profile.links" :key="link.url">
                    <a
                        :href="link.url"
                        rel="nofollow ugc noopener noreferrer"
                        target="_blank"
                        class="text-primary underline-offset-4 hover:underline"
                    >
                        {{ link.label || host(link.url) }}
                    </a>
                </li>
            </ul>

            <section
                v-for="section in sections"
                :key="section.module"
                class="mb-8 border-t pt-6"
                :aria-labelledby="`profile-${section.module}`"
            >
                <h2 :id="`profile-${section.module}`" class="mb-4 text-xl font-semibold">{{ section.title }}</h2>
                <ul class="space-y-4">
                    <li v-for="item in section.items" :key="item.url">
                        <a :href="item.url" class="font-medium text-primary underline-offset-4 hover:underline">{{
                            item.title
                        }}</a>
                        <span v-if="item.date" class="text-sm text-muted-foreground">
                            · <LocalTime :value="item.date" :options="{ dateStyle: 'medium' }" utc />
                        </span>
                        <p v-if="item.excerpt" class="mt-1 text-sm text-muted-foreground">{{ item.excerpt }}</p>
                    </li>
                </ul>
            </section>

            <ReportButton v-if="!own" module="profiles" kind="profile" :subject-id="profile.id" />
        </article>
    </SiteLayout>
</template>
