<script setup lang="ts">
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import { useForm } from '@inertiajs/vue3';
import { computed } from 'vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { LANGUAGE_NAMES, useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { SiteDetails } from '@/shared/types';

const props = defineProps<{ record: SiteDetails | null; languages: string[] }>();

const { t } = useI18n();

const APP_DEFAULT = 'app';

const form = useForm(
    props.record ? 'put' : 'post',
    props.record ? route('admin.sites.update', { site: props.record.id }) : route('admin.sites.store'),
    {
        name: props.record?.name ?? '',
        key: props.record?.key ?? '',
        hosts: props.record?.hosts.join('\n') ?? '',
        shared_media: props.record?.shared_media ?? true,
        locales: props.record?.locales ?? ([] as string[]),
        default_locale: props.record?.default_locale ?? APP_DEFAULT,
    },
);

const languageName = (code: string) => (LANGUAGE_NAMES[code] ? `${LANGUAGE_NAMES[code]} (${code})` : code);
const languageItems = computed(() => props.languages.map((code) => ({ value: code, label: languageName(code) })));
// The main language comes from the ones the site offers (all of the app's when none are ticked).
const mainItems = computed(() => [
    { value: APP_DEFAULT, label: t("The app's default") },
    ...(form.locales.length > 0 ? form.locales : props.languages).map((code) => ({
        value: code,
        label: languageName(code),
    })),
]);

form.transform((data) => ({
    ...data,
    default_locale: data.default_locale === APP_DEFAULT ? null : data.default_locale,
}));

useUnsavedChanges(form);
</script>

<template>
    <PageMeta :title="record ? t('Edit site: :name', { name: record.name }) : t('New site')" />

    <form class="max-w-2xl space-y-5" @submit.prevent="form.submit({ preserveScroll: true })">
        <UFormField :label="t('Name')" name="name" required :error="form.errors.name">
            <UInput v-model="form.name" class="w-full" maxlength="255" @blur="form.validate('name')" />
        </UFormField>

        <UFormField
            :label="t('Key')"
            name="key"
            required
            :help="t('A short name for code and logs, like shop.')"
            :error="form.errors.key"
        >
            <UInput v-model="form.key" class="w-full font-mono" maxlength="64" @blur="form.validate('key')" />
        </UFormField>

        <UFormField
            :label="t('Host names')"
            name="hosts"
            :help="
                record?.is_default
                    ? t('The default site also answers on every host no other site lists.')
                    : t('One per line, like shop.example.com. Point each at this server.')
            "
            :error="form.errors.hosts"
        >
            <UTextarea v-model="form.hosts" class="w-full font-mono" :rows="3" @blur="form.validate('hosts')" />
        </UFormField>

        <UFormField
            :label="t('Languages')"
            name="locales"
            :help="t('Leave all unticked to offer every language.')"
            :error="form.errors.locales"
        >
            <UCheckboxGroup v-model="form.locales" :items="languageItems" orientation="horizontal" />
        </UFormField>

        <UFormField
            :label="t('Main language')"
            name="default_locale"
            :help="t('The language its pages are written in first.')"
            :error="form.errors.default_locale"
        >
            <USelect v-model="form.default_locale" :items="mainItems" class="w-48" />
        </UFormField>

        <USwitch
            v-model="form.shared_media"
            :label="t('Share the media library')"
            :description="t('New uploads go to the library every site shares. Off: this site keeps its own files.')"
        />

        <div class="flex gap-2">
            <UButton type="submit" :label="record ? t('Save') : t('Add site')" :loading="form.processing" />
            <UButton :label="t('Back')" color="neutral" variant="ghost" :to="route('admin.sites.index')" />
        </div>
    </form>
</template>
