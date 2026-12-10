<script setup lang="ts">
// "Email me a sign-in link instead" under the site's login form (modules/magic_links).
import { Link, usePage } from '@inertiajs/vue3';
import { computed } from 'vue';
import { Button } from '@/site/components/ui/button';
import { useI18n } from '@/shared/i18n';

const props = defineProps<{ on: 'login' | 'register' }>();

const { t } = useI18n();
const page = usePage();
const enabled = computed(() => props.on === 'login' && Boolean(page.props.modules.magic_links));
</script>

<template>
    <Button v-if="enabled" variant="ghost" class="mt-2 w-full" as-child>
        <Link href="/login/link">{{ t(`Email me a sign-in link instead`) }}</Link>
    </Button>
</template>
