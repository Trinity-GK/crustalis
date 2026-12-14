<script setup lang="ts">
import { useUiLocale } from '@/admin/lib/locale';
import { Head, usePage } from '@inertiajs/vue3';
import LanguageSwitcher from '@/admin/components/LanguageSwitcher.vue';
import ThemeToggle from '@/admin/components/ThemeToggle.vue';
import { useI18n } from '@/shared/i18n';

// Stays mounted across the sign-in pages (named layout `auth`); pages set these through <PageMeta>.
defineProps<{ title?: string; description?: string }>();

const page = usePage();
const uiLocale = useUiLocale();
const { t } = useI18n();
</script>

<template>
    <Head :title="title" />

    <UApp :locale="uiLocale">
        <div class="flex min-h-screen flex-col items-center justify-center gap-6 bg-muted px-4 py-12">
            <div class="flex items-center gap-2 text-lg font-semibold">
                <UIcon name="i-lucide-panels-top-left" class="size-6 text-primary" />
                {{ page.props.appName }} <span class="font-normal text-muted">{{ t('Admin') }}</span>
            </div>

            <UCard class="w-full max-w-sm">
                <template #header>
                    <h1 class="text-lg font-semibold text-highlighted">{{ title }}</h1>
                    <p v-if="description" class="mt-1 text-sm text-muted">{{ description }}</p>
                </template>

                <UAlert
                    v-if="page.props.status"
                    class="mb-4"
                    color="success"
                    variant="subtle"
                    icon="i-lucide-circle-check"
                    :title="page.props.status"
                />

                <slot />
            </UCard>

            <div class="flex items-center gap-1">
                <LanguageSwitcher />
                <ThemeToggle />
            </div>
        </div>
    </UApp>
</template>
