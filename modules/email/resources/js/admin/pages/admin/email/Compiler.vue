<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { computed } from 'vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';

// Server side: modules/email/src/admin/compiler.rs. For the whole installation. The secret is never
// sent back, so its field starts empty and empty keeps it.
const props = defineProps<{
    settings: { compiler: string; apiAppId: string; hasSecret: boolean };
}>();

const { t } = useI18n();

const form = useForm({
    compiler: props.settings.compiler,
    api_app_id: props.settings.apiAppId,
    api_secret: '',
});

const compilers = computed(() => [
    {
        value: 'builtin',
        label: t('Built-in'),
        description: t(
            'Compiles on this server. Covers the MJML components people use; one it doesn’t support is refused when you save.',
        ),
    },
    {
        value: 'api',
        label: t('The MJML API'),
        description: t(
            'The official MJML service, with every component. Each template’s MJML is sent to it to compile.',
        ),
    },
]);

function save(): void {
    form.put(route('email.admin.compiler.update'), {
        preserveScroll: true,
        onSuccess: () => form.reset('api_secret'),
    });
}
</script>

<template>
    <PageMeta :title="t('MJML compiler')" />

    <form class="grid max-w-3xl gap-6" @submit.prevent="save">
        <p class="text-sm text-muted">
            {{ t('What turns email templates written in MJML into HTML, for every site.') }}
        </p>

        <UCard>
            <UFormField :error="form.errors.compiler">
                <URadioGroup v-model="form.compiler" :items="compilers" />
            </UFormField>
        </UCard>

        <UCard v-if="form.compiler === 'api'">
            <UAlert
                class="mb-4"
                color="warning"
                variant="subtle"
                icon="i-lucide-cloud-upload"
                :title="t('Template sources leave this server')"
                :description="
                    t(
                        'With the MJML API, the MJML of templates and campaigns is sent to api.mjml.io when it’s saved, previewed or first sent. Compiled emails are kept for 30 days, so a campaign is sent once, not once per person. If the service doesn’t answer, the built-in compiler is used.',
                    )
                "
            />
            <div class="grid gap-4 sm:grid-cols-2">
                <UFormField :label="t('Application id')" :error="form.errors.api_app_id">
                    <UInput v-model="form.api_app_id" autocomplete="off" class="w-full" />
                </UFormField>
                <UFormField :label="t('Secret key')" :error="form.errors.api_secret">
                    <UInput
                        v-model="form.api_secret"
                        type="password"
                        autocomplete="off"
                        :placeholder="settings.hasSecret ? t('Saved; type to replace it') : ''"
                        class="w-full"
                    />
                </UFormField>
            </div>
            <p class="mt-3 text-sm text-muted">
                {{ t('Both are under your account at mjml.io/api. Saving checks them with the service.') }}
            </p>
        </UCard>

        <div>
            <UButton type="submit" :label="t('Save')" :loading="form.processing" />
        </div>
    </form>
</template>
