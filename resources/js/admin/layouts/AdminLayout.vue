<script setup lang="ts">
import { Head, router, usePage } from '@inertiajs/vue3';
import type { NavigationMenuItem } from '@nuxt/ui';
import { computed } from 'vue';
import FlashToaster from '@/admin/components/FlashToaster.vue';
import { useSiteUrl } from '@/admin/lib/site';

defineProps<{ title: string }>();

const page = usePage();
const user = computed(() => page.props.auth.user);
const siteUrl = useSiteUrl();

const items = computed<NavigationMenuItem[][]>(() => [
    [
        { label: 'Overview', icon: 'i-lucide-layout-dashboard', to: '/admin', active: page.url === '/admin' },
        { label: 'Pages', icon: 'i-lucide-file-text', to: '/admin/pages', active: page.url.startsWith('/admin/pages') },
        ...(page.props.auth.can.manageUsers
            ? [
                  {
                      label: 'Users',
                      icon: 'i-lucide-users',
                      to: '/admin/users',
                      active: page.url.startsWith('/admin/users'),
                  },
              ]
            : []),
    ],
    [
        { label: 'View site', icon: 'i-lucide-external-link', to: siteUrl('/'), target: '_blank', active: false },
        { label: 'My account', icon: 'i-lucide-user-cog', to: '/settings/profile', active: false },
    ],
]);

function logout(): void {
    router.post('/logout');
}
</script>

<template>
    <Head :title="title" />

    <UApp>
        <FlashToaster />

        <UDashboardGroup>
            <UDashboardSidebar collapsible :ui="{ footer: 'border-t border-default' }">
                <template #header="{ collapsed }">
                    <div class="flex items-center gap-2 px-1 font-semibold">
                        <UIcon name="i-lucide-panels-top-left" class="size-5 text-primary" />
                        <span v-if="!collapsed">{{ page.props.appName }}</span>
                    </div>
                </template>

                <template #default="{ collapsed }">
                    <UNavigationMenu :items="items[0]" orientation="vertical" :collapsed="collapsed" />
                    <UNavigationMenu :items="items[1]" orientation="vertical" :collapsed="collapsed" class="mt-auto" />
                </template>

                <template #footer="{ collapsed }">
                    <div class="flex w-full items-center gap-2">
                        <UAvatar :alt="user?.name" size="sm" />
                        <div v-if="!collapsed" class="min-w-0 flex-1">
                            <p class="truncate text-sm font-medium">{{ user?.name }}</p>
                            <p class="truncate text-xs text-muted capitalize">{{ user?.role }}</p>
                        </div>
                        <UButton
                            icon="i-lucide-log-out"
                            color="neutral"
                            variant="ghost"
                            aria-label="Log out"
                            @click="logout"
                        />
                    </div>
                </template>
            </UDashboardSidebar>

            <UDashboardPanel>
                <template #header>
                    <UDashboardNavbar :title="title">
                        <template #right>
                            <slot name="actions" />
                        </template>
                    </UDashboardNavbar>
                </template>

                <template #body>
                    <slot />
                </template>
            </UDashboardPanel>
        </UDashboardGroup>
    </UApp>
</template>
