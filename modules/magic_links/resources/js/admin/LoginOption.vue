<script setup lang="ts">
// "Email me a sign-in link instead" under the admin's login form (modules/magic_links).
import { usePage } from '@inertiajs/vue3';
import { computed } from 'vue';
import { useI18n } from '@/shared/i18n';

defineProps<{ on: 'login' | 'register' }>();

const { t } = useI18n();
const page = usePage();
const enabled = computed(() => Boolean(page.props.modules.magic_links));
</script>

<template>
    <UButton
        v-if="enabled"
        :label="t('Email me a sign-in link instead')"
        to="/login/link"
        color="neutral"
        variant="ghost"
        block
        class="mt-2"
    />
</template>
