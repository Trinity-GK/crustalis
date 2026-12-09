<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { computed } from 'vue';
import MarkdownEditor from '@/admin/components/MarkdownEditor.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { NewsletterCampaign } from '@/shared/types';

const props = defineProps<{ campaign: NewsletterCampaign | null; languages: string[] }>();

const { t } = useI18n();

// Select options can't have an empty value, so "all languages" is `all` here and null on the server.
const form = useForm(
    props.campaign ? 'put' : 'post',
    props.campaign
        ? route('newsletter.admin.campaigns.update', { campaign: props.campaign.id })
        : route('newsletter.admin.campaigns.store'),
    {
        subject: props.campaign?.subject ?? '',
        body: props.campaign?.body ?? '',
        locale: props.campaign?.locale ?? 'all',
    },
);

const languages = computed(() => [
    { label: t('All languages'), value: 'all' },
    ...props.languages.map((code) => ({ label: code, value: code })),
]);

function save(): void {
    form.transform((data) => ({ ...data, locale: data.locale === 'all' ? null : data.locale })).submit({
        preserveScroll: true,
    });
}

useUnsavedChanges(form);
</script>

<template>
    <PageMeta :title="props.campaign ? t('Edit campaign') : t('New campaign')" />
    <form class="max-w-3xl space-y-5" novalidate @submit.prevent="save">
        <UFormField :label="t('Subject')" name="subject" required :error="form.errors.subject">
            <UInput v-model="form.subject" class="w-full" maxlength="200" @blur="form.validate('subject')" />
        </UFormField>
        <UFormField
            :label="t('Language')"
            name="locale"
            :help="t('Only confirmed subscribers in this language get it.')"
            :error="form.errors.locale"
        >
            <USelect v-model="form.locale" :items="languages" class="w-64" />
        </UFormField>
        <UFormField
            :label="t('Body')"
            name="body"
            required
            :help="t('Markdown. Links stay as written: nothing is tracked.')"
            :error="form.errors.body"
        >
            <MarkdownEditor v-model="form.body" :rows="18" />
        </UFormField>

        <div class="flex gap-2">
            <UButton type="submit" :label="t('Save and preview')" :loading="form.processing" />
            <UButton
                :label="t('Cancel')"
                color="neutral"
                variant="ghost"
                :to="
                    props.campaign
                        ? route('newsletter.admin.campaigns.show', { campaign: props.campaign.id })
                        : route('newsletter.admin.campaigns.index')
                "
            />
        </div>
    </form>
</template>
