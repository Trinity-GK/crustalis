<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import InputError from '@/site/components/InputError.vue';
import SettingsLayout from '@/site/layouts/SettingsLayout.vue';
import { Alert, AlertDescription, AlertTitle } from '@/site/components/ui/alert';
import { Button } from '@/site/components/ui/button';
import { Checkbox } from '@/site/components/ui/checkbox';
import { Input } from '@/site/components/ui/input';
import { Label } from '@/site/components/ui/label';
import { useI18n } from '@/shared/i18n';
import type { ProfileLink } from '@/shared/types';

// Server side: modules/profiles/src/settings.rs (the picture: avatars.rs).
const props = defineProps<{
    profile: {
        handle: string;
        display_name: string;
        bio: string;
        links: ProfileLink[];
        public: boolean;
        searchable: boolean;
    };
    avatarUrl: string | null;
    url: string | null;
    hidden: boolean;
    saved: boolean;
    maxLinks: number;
}>();

const { t } = useI18n();
// In the script: a static `//` inside the v-for confuses vue-tsc's template parsing.
const urlHint = 'https://';

const form = useForm({
    handle: props.profile.handle,
    display_name: props.profile.display_name,
    bio: props.profile.bio,
    links: props.profile.links.map((link) => ({ ...link })),
    public: props.profile.public,
    searchable: props.profile.searchable,
});

function addLink(): void {
    form.links.push({ label: '', url: '' });
}

function save(): void {
    form.transform((data) => ({
        handle: data.handle,
        display_name: data.display_name,
        bio: data.bio,
        public: data.public,
        searchable: data.public && data.searchable,
        link_labels: data.links.map((link) => link.label),
        link_urls: data.links.map((link) => link.url),
    })).put('/settings/public-profile', {
        preserveScroll: true,
        // Show the links as saved: empty rows are dropped.
        onSuccess: () => {
            form.links = props.profile.links.map((link) => ({ ...link }));
            form.defaults();
        },
    });
}

const file = ref<HTMLInputElement>();
const picture = useForm({ avatar: null as File | null });

function upload(event: Event): void {
    picture.avatar = (event.target as HTMLInputElement).files?.[0] ?? null;
    if (!picture.avatar) return;
    picture.post('/settings/public-profile/avatar', {
        preserveScroll: true,
        forceFormData: true,
        onFinish: () => {
            picture.reset();
            if (file.value) file.value.value = '';
        },
    });
}

function removePicture(): void {
    router.delete('/settings/public-profile/avatar', { preserveScroll: true });
}

const initials = computed(() =>
    form.display_name
        .split(/\s+/)
        .filter(Boolean)
        .slice(0, 2)
        .map((part) => part[0]?.toUpperCase())
        .join(''),
);
</script>

<template>
    <SettingsLayout
        :title="t(`Public profile`)"
        :description="t(`A page about you that others on this site can see, if you turn it on.`)"
    >
        <Alert v-if="hidden" variant="destructive" class="mb-6">
            <AlertTitle>{{ t(`Staff hid your profile`) }}</AlertTitle>
            <AlertDescription>{{ t(`Nobody else can see it until they show it again.`) }}</AlertDescription>
        </Alert>
        <p v-else-if="url" class="mb-6 text-sm">
            {{ t(`Your profile is at`) }}
            <a :href="url" class="text-primary underline-offset-4 hover:underline">{{ url }}</a>
        </p>

        <form class="grid gap-5" novalidate @submit.prevent="save">
            <Label class="font-normal">
                <Checkbox v-model="form.public" />
                {{ t(`Show my profile to everyone`) }}
            </Label>

            <div class="grid gap-2">
                <Label for="handle">{{ t(`Handle`) }}</Label>
                <div class="flex items-center gap-1">
                    <span class="text-sm text-muted-foreground">/people/</span>
                    <Input
                        id="handle"
                        v-model="form.handle"
                        maxlength="30"
                        autocomplete="off"
                        autocapitalize="none"
                        spellcheck="false"
                        required
                        :aria-invalid="Boolean(form.errors.handle)"
                        aria-describedby="handle-help"
                    />
                </div>
                <p id="handle-help" class="text-xs text-muted-foreground">
                    {{ t(`3 to 30 lowercase letters, digits, - and _, starting with a letter.`) }}
                </p>
                <InputError :message="form.errors.handle" />
            </div>

            <div class="grid gap-2">
                <Label for="display_name">{{ t(`Display name`) }}</Label>
                <Input
                    id="display_name"
                    v-model="form.display_name"
                    maxlength="60"
                    required
                    :aria-invalid="Boolean(form.errors.display_name)"
                />
                <InputError :message="form.errors.display_name" />
            </div>

            <div class="grid gap-2">
                <Label for="bio">{{ t(`About you`) }}</Label>
                <textarea
                    id="bio"
                    v-model="form.bio"
                    rows="4"
                    maxlength="600"
                    class="rounded-md border bg-background px-3 py-2 text-sm"
                    :aria-invalid="Boolean(form.errors.bio)"
                    aria-describedby="bio-count"
                />
                <p id="bio-count" class="text-xs text-muted-foreground">{{ form.bio.length }} / 600</p>
                <InputError :message="form.errors.bio" />
            </div>

            <fieldset class="grid gap-2">
                <legend class="mb-2 text-sm font-medium">{{ t(`Links`) }}</legend>
                <div v-for="(link, index) in form.links" :key="index" class="flex flex-wrap gap-2">
                    <Input
                        v-model="link.label"
                        class="w-40"
                        maxlength="40"
                        :placeholder="t(`Label`)"
                        :aria-label="t('Label of link :number', { number: index + 1 })"
                    />
                    <Input
                        v-model="link.url"
                        class="min-w-0 flex-1"
                        type="url"
                        maxlength="300"
                        :placeholder="urlHint"
                        :aria-label="t('Address of link :number', { number: index + 1 })"
                    />
                    <Button type="button" variant="ghost" size="sm" @click="form.links.splice(index, 1)">
                        {{ t(`Remove`) }}
                    </Button>
                </div>
                <div v-if="form.links.length < maxLinks">
                    <Button type="button" variant="outline" size="sm" @click="addLink">{{ t(`Add a link`) }}</Button>
                </div>
                <InputError :message="form.errors.links" />
            </fieldset>

            <Label class="font-normal">
                <Checkbox v-model="form.searchable" :disabled="!form.public" />
                {{ t(`Let search engines find my profile`) }}
            </Label>

            <div>
                <Button type="submit" :disabled="form.processing">{{ t(`Save profile`) }}</Button>
            </div>
        </form>

        <section class="mt-10 grid gap-3" aria-labelledby="picture-heading">
            <h2 id="picture-heading" class="font-medium">{{ t(`Picture`) }}</h2>
            <div class="flex items-center gap-4">
                <span class="flex size-16 shrink-0 items-center justify-center overflow-hidden rounded-full bg-muted">
                    <img v-if="avatarUrl" :src="avatarUrl" alt="" class="size-full object-cover" />
                    <span v-else aria-hidden="true">{{ initials }}</span>
                </span>
                <div class="grid min-w-0 flex-1 gap-2">
                    <p v-if="!saved" class="text-sm text-muted-foreground">
                        {{ t(`Save your profile first, then add a picture.`) }}
                    </p>
                    <div v-else class="flex flex-wrap gap-2">
                        <!-- The browser's own control speaks the browser's language: the button speaks the site's. -->
                        <input
                            id="avatar"
                            ref="file"
                            type="file"
                            accept="image/jpeg,image/png,image/gif,image/webp"
                            class="sr-only"
                            tabindex="-1"
                            aria-hidden="true"
                            :disabled="picture.processing"
                            @change="upload"
                        />
                        <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            :disabled="picture.processing"
                            @click="file?.click()"
                        >
                            {{ t(`Choose a picture`) }}
                        </Button>
                        <Button v-if="avatarUrl" type="button" variant="ghost" size="sm" @click="removePicture">
                            {{ t(`Remove picture`) }}
                        </Button>
                    </div>
                    <p class="text-xs text-muted-foreground">
                        {{
                            t(
                                `Up to 5 MB. We keep a small square from the middle, without the file's location or camera details.`,
                            )
                        }}
                    </p>
                    <InputError :message="picture.errors.avatar" />
                </div>
            </div>
        </section>
    </SettingsLayout>
</template>
