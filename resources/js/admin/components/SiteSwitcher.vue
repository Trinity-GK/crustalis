<script setup lang="ts">
import { router, usePage } from '@inertiajs/vue3';
import type { DropdownMenuItem } from '@nuxt/ui';
import { computed } from 'vue';
import { confirmDiscardingChanges } from '@/admin/lib/unsaved';
import { useI18n } from '@/shared/i18n';
import type { SharedProps } from '@/shared/types';

// Which site the admin panel works on, for admins of an installation with several sites.
const page = usePage<SharedProps>();
const { t } = useI18n();

const current = computed(() => page.props.sites?.choices.find((site) => site.id === page.props.sites?.current));

const items = computed<DropdownMenuItem[]>(() =>
    (page.props.sites?.choices ?? []).map((site) => ({
        label: site.name,
        type: 'checkbox' as const,
        checked: site.id === page.props.sites?.current,
        onSelect: () => {
            if (site.id !== page.props.sites?.current && confirmDiscardingChanges()) {
                router.put('/admin/current-site', { site: site.id, section: window.location.pathname });
            }
        },
    })),
);
</script>

<template>
    <UDropdownMenu v-if="page.props.sites" :items="items">
        <UButton
            icon="i-lucide-globe"
            color="neutral"
            variant="ghost"
            :label="current?.name"
            :aria-label="t('Site')"
            data-test="site-switcher"
        />
    </UDropdownMenu>
</template>
