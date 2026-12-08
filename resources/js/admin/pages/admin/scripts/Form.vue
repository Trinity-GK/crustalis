<script setup lang="ts">
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import { useForm } from '@inertiajs/vue3';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { ThirdPartyScript } from '@/shared/types';

const props = defineProps<{ script: ThirdPartyScript | null; categories: string[] }>();

const { t } = useI18n();

// Kept out of the template: a `//` in a template attribute trips up vue-tsc.
const addressPlaceholder = 'https://stats.example.com/script.js';
const originsPlaceholder = 'https://collect.example.com';

const form = useForm(
    props.script ? 'put' : 'post',
    props.script ? `/admin/scripts/${props.script.id}` : '/admin/scripts',
    {
        name: props.script?.name ?? '',
        address: props.script?.url ?? '',
        category: props.script?.category ?? 'analytics',
        connect_origins: props.script?.connect_origins ?? '',
        active: props.script?.active ?? true,
    },
);

const categoryItems = props.categories.map((value) => ({
    value,
    label: value === 'analytics' ? t('Analytics') : t('Marketing'),
}));

useUnsavedChanges(form);
</script>

<template>
    <PageMeta :title="script ? t('Edit script: :name', { name: script.name }) : t('New script')" />

    <form class="max-w-2xl space-y-5" @submit.prevent="form.submit({ preserveScroll: true })">
        <UFormField
            :label="t('Name')"
            name="name"
            required
            :help="t('Shown to visitors in the consent banner.')"
            :error="form.errors.name"
        >
            <UInput v-model="form.name" class="w-full" maxlength="100" @blur="form.validate('name')" />
        </UFormField>

        <UFormField :label="t('Script address')" name="address" required :error="form.errors.address">
            <UInput
                v-model="form.address"
                class="w-full font-mono"
                type="url"
                maxlength="2048"
                :placeholder="addressPlaceholder"
                @blur="form.validate('address')"
            />
        </UFormField>

        <UFormField :label="t('Category')" name="category" required :error="form.errors.category">
            <URadioGroup v-model="form.category" :items="categoryItems" orientation="horizontal" />
        </UFormField>

        <UFormField
            :label="t('Also sends data to')"
            name="connect_origins"
            :help="t('Other https origins the script reports to, one per line. Its own origin is allowed already.')"
            :error="form.errors.connect_origins"
        >
            <UTextarea
                v-model="form.connect_origins"
                class="w-full font-mono"
                :rows="3"
                :placeholder="originsPlaceholder"
                @blur="form.validate('connect_origins')"
            />
        </UFormField>

        <USwitch v-model="form.active" :label="t('Active')" />

        <div class="flex gap-2">
            <UButton type="submit" :label="script ? t('Save') : t('Add script')" :loading="form.processing" />
            <UButton
                :label="t('Back')"
                color="neutral"
                variant="ghost"
                :to="route('admin.third_party_scripts.index')"
            />
        </div>
    </form>
</template>
