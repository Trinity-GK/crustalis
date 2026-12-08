<script setup lang="ts">
import PageMeta from '@/admin/components/PageMeta.vue';
import { useForm } from '@inertiajs/vue3';
import { ref } from 'vue';
import { useI18n } from '@/shared/i18n';

defineProps<{ email: string }>();

const { t } = useI18n();
const confirming = ref(false);
const form = useForm({ password: '' });

function destroy(): void {
    form.delete('/settings/account', { preserveScroll: true, onFinish: () => form.reset() });
}
</script>

<template>
    <PageMeta :title="t('Your data')" :description="t('Download what we keep about you, or delete your account.')" />
    <div class="max-w-xl space-y-8">
        <section class="space-y-3">
            <h2 class="font-medium text-highlighted">{{ t('Download your data') }}</h2>
            <p class="text-sm text-muted">
                {{
                    t(
                        'One JSON file with your profile, sessions, API tokens, account activity, and the pages, files and messages linked to you.',
                    )
                }}
            </p>
            <UButton
                :label="t('Download (JSON)')"
                icon="i-lucide-download"
                color="neutral"
                variant="outline"
                href="/settings/account/export"
                external
            />
        </section>

        <UAlert
            color="error"
            variant="subtle"
            icon="i-lucide-triangle-alert"
            :title="t('Delete your account')"
            :description="
                t(
                    'This removes :email, your sessions, API tokens and messages for good. Pages you wrote stay, without your name. It can’t be undone.',
                    { email },
                )
            "
        />
        <UButton v-if="!confirming" :label="t('Delete account…')" color="error" @click="confirming = true" />
        <form v-else class="space-y-3" @submit.prevent="destroy">
            <UFormField :label="t('Enter your password to confirm')" name="password" :error="form.errors.password">
                <UInput
                    v-model="form.password"
                    type="password"
                    autocomplete="current-password"
                    class="w-full"
                    autofocus
                />
            </UFormField>
            <div class="flex gap-2">
                <UButton type="submit" :label="t('Delete my account')" color="error" :loading="form.processing" />
                <UButton :label="t('Cancel')" color="neutral" variant="ghost" @click="confirming = false" />
            </div>
        </form>
    </div>
</template>
