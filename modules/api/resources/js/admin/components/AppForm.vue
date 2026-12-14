<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { computed } from 'vue';
import { useI18n } from '@/shared/i18n';
import type { ApiApp, ApiScope } from '@/shared/types';

// Registers an app, or changes one (`app`). Server side: modules/api/src/admin/apps.rs.
const props = defineProps<{ app?: ApiApp; scopes: ApiScope[] }>();
const emit = defineEmits<{ saved: [] }>();

const { t } = useI18n();
const example = 'https://app.example/callback';

const form = useForm({
    name: props.app?.name ?? '',
    redirect_uris: (props.app?.redirectUris ?? []).join('\n'),
    scopes: props.app?.scopes ?? ['profile:read'],
});

const scopeItems = computed(() =>
    props.scopes.map((scope) => ({ label: `${scope.key} · ${t(scope.title)}`, value: scope.key })),
);

function save(): void {
    form.transform((data) => ({
        ...data,
        redirect_uris: data.redirect_uris
            .split('\n')
            .map((uri) => uri.trim())
            .filter(Boolean),
    }));
    const options = {
        preserveScroll: true,
        onSuccess: () => {
            if (!props.app) {
                form.reset();
            }
            emit('saved');
        },
    };
    if (props.app) {
        form.put(`/admin/api/apps/${props.app.id}`, options);
    } else {
        form.post('/admin/api/apps', options);
    }
}
</script>

<template>
    <form class="space-y-4" @submit.prevent="save">
        <UFormField
            :label="t('Name')"
            name="name"
            :help="t('People see it on the consent screen.')"
            :error="form.errors.name"
        >
            <UInput v-model="form.name" maxlength="100" required class="w-full" />
        </UFormField>

        <UFormField
            :label="t('Redirect addresses')"
            name="redirect_uris"
            :help="t('One per line. Sign-ins return only to these, matched exactly.')"
            :error="form.errors.redirect_uris"
        >
            <UTextarea v-model="form.redirect_uris" :rows="3" class="w-full font-mono" :placeholder="example" />
        </UFormField>

        <UFormField
            :label="t('What it may ask for')"
            name="scopes"
            :help="
                t('People grant only what they could put on a token of their own, and writing only when they tick it.')
            "
            :error="form.errors.scopes"
        >
            <UCheckboxGroup v-model="form.scopes" :items="scopeItems" />
        </UFormField>

        <UButton type="submit" :label="app ? t('Save') : t('Register app')" :loading="form.processing" />
    </form>
</template>
