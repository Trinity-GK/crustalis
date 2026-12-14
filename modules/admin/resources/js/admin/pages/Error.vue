<script setup lang="ts">
import { useUiLocale } from '@/admin/lib/locale';
import { Head } from '@inertiajs/vue3';
import { useI18n } from '@/shared/i18n';

defineProps<{ error: { status: number; message: string } }>();
const uiLocale = useUiLocale();
const { t } = useI18n();
const canGoBack = window.history.length > 1;
const goBack = () => window.history.back();
const reload = () => window.location.reload();
</script>

<template>
    <Head :title="String(error.status)" />

    <UApp :locale="uiLocale">
        <main class="flex min-h-screen flex-col items-center justify-center gap-3 px-6 text-center">
            <p class="text-sm font-medium text-primary">{{ error.status }}</p>
            <h1 class="text-2xl font-semibold text-highlighted">{{ error.message }}</h1>
            <div class="mt-2 flex flex-wrap justify-center gap-2">
                <!-- 419: the page sat open past its session; reloading gets a fresh one. -->
                <UButton v-if="error.status === 419" :label="t('Reload the page')" @click="reload" />
                <UButton
                    v-else-if="canGoBack"
                    :label="t('Go back')"
                    color="neutral"
                    variant="outline"
                    @click="goBack"
                />
                <UButton :label="t('Back to the admin panel')" color="neutral" variant="outline" to="/admin" />
            </div>
        </main>
    </UApp>
</template>
