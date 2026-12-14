<script setup lang="ts">
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import PageMeta from '@/admin/components/PageMeta.vue';
import type { SiteSettings } from '@/shared/types';
import { useForm } from '@inertiajs/vue3';
import { useI18n } from '@/shared/i18n';

const props = defineProps<{
    settings: SiteSettings;
    /** Installed modules with settings of their own (Module::settings). */
    moduleSettings: { name: string; title: string }[];
}>();

const { t } = useI18n();

// Precognition: checked live by the same Rust rules as the save.
const form = useForm('put', '/admin/settings', {
    site_name: props.settings.siteName,
    tagline: props.settings.tagline,
    contact_email: props.settings.contactEmail,
    footer_text: props.settings.footerText,
    block_publishing_with_errors: props.settings.blockPublishingWithErrors,
});

useUnsavedChanges(form);
</script>

<template>
    <PageMeta :title="t('Settings')" />
    <form class="max-w-xl space-y-5" @submit.prevent="form.submit({ preserveScroll: true })">
        <UFormField :label="t('Site name')" name="site_name" required :error="form.errors.site_name">
            <UInput v-model="form.site_name" class="w-full" maxlength="80" @blur="form.validate('site_name')" />
        </UFormField>
        <UFormField
            :label="t('Tagline')"
            name="tagline"
            :help="t('Shown on the home page.')"
            :error="form.errors.tagline"
        >
            <UInput v-model="form.tagline" class="w-full" maxlength="160" @blur="form.validate('tagline')" />
        </UFormField>
        <UFormField :label="t('Contact email')" name="contact_email" :error="form.errors.contact_email">
            <UInput v-model="form.contact_email" type="email" class="w-full" @blur="form.validate('contact_email')" />
        </UFormField>
        <UFormField :label="t('Footer text')" name="footer_text" :error="form.errors.footer_text">
            <UTextarea
                v-model="form.footer_text"
                class="w-full"
                :rows="2"
                maxlength="500"
                @blur="form.validate('footer_text')"
            />
        </UFormField>
        <UFormField
            name="block_publishing_with_errors"
            :help="t('Off, the editor asks before publishing a page whose checks found errors.')"
            :error="form.errors.block_publishing_with_errors"
        >
            <USwitch
                v-model="form.block_publishing_with_errors"
                :label="t('Block publishing while the checks find errors')"
            />
        </UFormField>
        <UButton type="submit" :label="t('Save settings')" :loading="form.processing" />
    </form>

    <section v-if="moduleSettings.length" class="mt-10 max-w-xl space-y-3">
        <h2 class="text-sm font-semibold text-highlighted">{{ t('Module settings') }}</h2>
        <div class="flex flex-wrap gap-2">
            <UButton
                v-for="module in moduleSettings"
                :key="module.name"
                :label="module.title"
                icon="i-lucide-puzzle"
                color="neutral"
                variant="outline"
                :to="`/admin/settings/modules/${module.name}`"
            />
        </div>
    </section>
</template>
