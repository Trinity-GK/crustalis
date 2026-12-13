<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { FeatureFlag, FlagRoleOption } from '@/shared/types';

const props = defineProps<{ flag: FeatureFlag | null; roles: FlagRoleOption[] }>();

const { t } = useI18n();

const form = useForm(
    props.flag ? 'put' : 'post',
    props.flag
        ? route('feature_flags.admin.flags.update', { feature_flag: props.flag.id })
        : route('feature_flags.admin.flags.store'),
    {
        key: props.flag?.key ?? '',
        description: props.flag?.description ?? '',
        state: props.flag?.state ?? 'off',
        roles: props.flag?.roles ? props.flag.roles.split(',') : ([] as string[]),
        percent: props.flag?.percent ?? 0,
    },
);

const states = [
    { value: 'off', label: t('Off') },
    { value: 'on', label: t('On for everyone') },
    { value: 'some', label: t('On for some') },
];

useUnsavedChanges(form);
</script>

<template>
    <PageMeta :title="flag ? t('Edit flag: :key', { key: flag.key }) : t('New flag')" />

    <form class="max-w-2xl space-y-5" @submit.prevent="form.submit({ preserveScroll: true })">
        <UFormField
            :label="t('Key')"
            name="key"
            required
            :help="t('What code and flag blocks ask for, such as new-pricing.')"
            :error="form.errors.key"
        >
            <UInput v-model="form.key" class="w-full font-mono" maxlength="64" />
        </UFormField>

        <UFormField :label="t('Description')" name="description" :error="form.errors.description">
            <UInput v-model="form.description" class="w-full" maxlength="255" />
        </UFormField>

        <UFormField :label="t('State')" name="state" required :error="form.errors.state">
            <URadioGroup v-model="form.state" :items="states" />
        </UFormField>

        <template v-if="form.state === 'some'">
            <UFormField
                :label="t('Roles')"
                name="roles"
                :help="t('Signed-in people with these roles.')"
                :error="form.errors.roles"
            >
                <USelectMenu v-model="form.roles" :items="roles" value-key="value" multiple class="w-full" />
            </UFormField>

            <UFormField
                :label="t('Share of visitors')"
                name="percent"
                :help="
                    t(
                        'Signed-in people, and visitors who agreed to analytics. Each keeps their answer as the share grows.',
                    )
                "
                :error="form.errors.percent"
            >
                <div class="flex items-center gap-3">
                    <USlider v-model="form.percent" :min="0" :max="100" class="w-64" />
                    <span class="w-12 text-sm tabular-nums">{{ form.percent }}%</span>
                </div>
            </UFormField>
        </template>

        <div class="flex gap-2">
            <UButton type="submit" :label="flag ? t('Save') : t('Add flag')" :loading="form.processing" />
            <UButton :label="t('Back')" color="neutral" variant="ghost" :to="route('feature_flags.admin.index')" />
        </div>
    </form>
</template>
