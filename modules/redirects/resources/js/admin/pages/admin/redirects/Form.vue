<script setup lang="ts">
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import { useForm } from '@inertiajs/vue3';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import type { SiteRedirect } from '@/shared/types';

const props = defineProps<{ redirect: SiteRedirect | null; from: string }>();

const { t } = useI18n();

// Kept out of the template: a `//` in a template attribute trips up vue-tsc.
const toPlaceholder = '/pages/new-address or https://example.com/';

const form = useForm(
    props.redirect ? 'put' : 'post',
    props.redirect ? `/admin/redirects/${props.redirect.id}` : '/admin/redirects',
    {
        from_path: props.redirect?.from_path ?? props.from,
        to: props.redirect?.to ?? '',
        status: props.redirect?.status ?? 301,
        note: props.redirect?.note ?? '',
        from_log: !props.redirect && props.from !== '',
    },
);

const statuses = [
    { label: t('Permanent (301)'), value: 301 },
    { label: t('Temporary (302)'), value: 302 },
];

useUnsavedChanges(form);
</script>

<template>
    <PageMeta :title="redirect ? t('Edit redirect') : t('New redirect')" />

    <form class="max-w-2xl space-y-5" @submit.prevent="form.submit({ preserveScroll: true })">
        <UFormField
            :label="t('From')"
            name="from_path"
            required
            :help="t('A path on this site, like /old-page. The admin and sign-in paths can\'t be redirected.')"
            :error="form.errors.from_path"
        >
            <UInput v-model="form.from_path" class="w-full font-mono" maxlength="255" placeholder="/old-page" />
        </UFormField>
        <UFormField
            :label="t('To')"
            name="to"
            required
            :help="t('A path on this site, or the full address of another site.')"
            :error="form.errors.to"
        >
            <UInput v-model="form.to" class="w-full font-mono" maxlength="2048" :placeholder="toPlaceholder" />
        </UFormField>
        <UFormField :label="t('Type')" name="status" :error="form.errors.status">
            <USelect v-model="form.status" :items="statuses" class="w-full" />
        </UFormField>
        <UFormField :label="t('Note')" name="note" :error="form.errors.note">
            <UTextarea v-model="form.note" class="w-full" :rows="2" maxlength="500" />
        </UFormField>
        <div class="flex gap-2">
            <UButton type="submit" :label="t('Save redirect')" :loading="form.processing" />
            <UButton
                :label="t('Back')"
                color="neutral"
                variant="outline"
                :to="form.from_log ? '/admin/not-found' : '/admin/redirects'"
            />
        </div>
    </form>
</template>
