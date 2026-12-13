<script setup lang="ts">
import { useUiLocale } from '@/admin/lib/locale';
import { Head, router, usePage } from '@inertiajs/vue3';
import type { NavigationMenuItem } from '@nuxt/ui';
import { computed } from 'vue';
import CommandPalette from '@/admin/components/CommandPalette.vue';
import FlashToaster from '@/admin/components/FlashToaster.vue';
import LanguageSwitcher from '@/admin/components/LanguageSwitcher.vue';
import ModuleHeaderItems from '@/admin/components/ModuleHeaderItems.vue';
import SiteSwitcher from '@/admin/components/SiteSwitcher.vue';
import ThemeToggle from '@/admin/components/ThemeToggle.vue';
import { useSiteUrl } from '@/admin/lib/site';
import { fileUnder, flatten, moduleEntries, navItem, type ModuleNavEntry, type ModuleNavLink } from '@/admin/modules';
import { nav as moduleNav } from 'virtual:cms-modules/admin';
import { useI18n } from '@/shared/i18n';

// Stays mounted while pages change; pages set the title through <PageMeta> (named layout `app`).
defineProps<{ title?: string }>();

const page = usePage();
const user = computed(() => page.props.auth.user);
const siteUrl = useSiteUrl();
const { t } = useI18n();

const can = computed(() => page.props.auth.can);

function entry(label: string, icon: string, to: string, allowed = true): ModuleNavEntry[] {
    return allowed ? [{ label, icon, to }] : [];
}

function link(label: string, to: string, allowed = true): ModuleNavLink[] {
    return allowed ? [{ label, to }] : [];
}

/** A core group: a submenu of its own screens and those modules file under it, or nothing if empty. */
function group(label: string, icon: string, children: ModuleNavLink[]): ModuleNavEntry[] {
    return children.length > 0 ? [{ label, icon, to: children[0].to, children }] : [];
}

const items = computed<NavigationMenuItem[][]>(() => {
    const modules = moduleEntries(moduleNav, { t, props: page.props });
    const main: ModuleNavEntry[] = [
        ...entry(t('Overview'), 'i-lucide-layout-dashboard', '/admin'),
        ...entry(t('Pages'), 'i-lucide-file-text', '/admin/pages', can.value.managePages).map((pages) => ({
            ...pages,
            ownLabel: t('All pages'),
        })),
        ...entry(t('Posts'), 'i-lucide-newspaper', '/admin/content/post', can.value.managePosts),
        // Content types modules add, those this person may view (PageHooks::content_types).
        ...page.props.auth.content_types.map((kind) => ({
            label: t(kind.plural),
            icon: kind.icon,
            to: `/admin/content/${kind.key}`,
        })),
        ...entry(t('Globals'), 'i-lucide-globe', '/admin/globals', can.value.editGlobals),
        ...entry(t('Media'), 'i-lucide-image', '/admin/media', can.value.manageMedia),
        ...entry(t('Users'), 'i-lucide-users', '/admin/users', can.value.manageUsers),
        ...entry(t('Roles'), 'i-lucide-shield', '/admin/roles', can.value.manageRoles),
        ...modules.main,
        ...group(t('Settings'), 'i-lucide-settings', [
            ...link(t('General'), '/admin/settings', can.value.manageSettings),
            ...link(t('Content model'), '/admin/content-model', can.value.manageContentModel),
            ...link(t('Email delivery'), '/admin/settings/email', can.value.manageMailDelivery),
            ...(modules.under.get('settings') ?? []),
        ]),
        ...group(t('System'), 'i-lucide-server', [
            ...link(t('Status'), '/admin/system', can.value.manageSystem),
            ...link(t('Modules'), '/admin/modules', can.value.manageSystem),
            ...link(t('Sites'), '/admin/sites', can.value.manageSites),
            ...link(t('Audit log'), '/admin/audit', can.value.viewAudit),
            ...(modules.under.get('system') ?? []),
        ]),
    ];

    return [
        fileUnder(main, modules.under).map((item) => navItem(item, page.url)),
        [
            {
                label: t('View site'),
                icon: 'i-lucide-external-link',
                to: siteUrl('/'),
                target: '_blank',
                active: false,
            },
            {
                label: t('My account'),
                icon: 'i-lucide-user-cog',
                to: '/settings/profile',
                active: page.url.startsWith('/settings'),
            },
        ],
    ];
});

// Everything in the sidebar is also in the command palette.
const destinations = computed(() => flatten([...items.value[0], ...items.value[1]]));

function logout(): void {
    router.post('/logout');
}
const uiLocale = useUiLocale();

// Long labels (module screens, translations) wrap onto a second line instead of being cut off.
const menuUi = {
    linkLabel: 'whitespace-normal text-start',
    childLinkLabel: 'whitespace-normal text-start',
};
</script>

<template>
    <Head :title="title" />

    <UApp :locale="uiLocale">
        <FlashToaster />

        <!-- Sized in rem, not the default % of the window, so labels fit on a laptop screen too. -->
        <UDashboardGroup unit="rem">
            <CommandPalette :navigation="destinations" />
            <UDashboardSidebar
                collapsible
                resizable
                :default-size="16"
                :min-size="14"
                :max-size="24"
                :ui="{ footer: 'border-t border-default' }"
            >
                <template #header="{ collapsed }">
                    <div class="flex items-center gap-2 px-1 font-semibold">
                        <UIcon name="i-lucide-panels-top-left" class="size-5 text-primary" />
                        <span v-if="!collapsed">{{ page.props.appName }}</span>
                    </div>
                </template>

                <template #default="{ collapsed }">
                    <UDashboardSearchButton :collapsed="collapsed" :label="t('Search…')" />
                    <UNavigationMenu :items="items[0]" orientation="vertical" :collapsed="collapsed" :ui="menuUi" />
                    <UNavigationMenu
                        :items="items[1]"
                        orientation="vertical"
                        :collapsed="collapsed"
                        :ui="menuUi"
                        class="mt-auto"
                    />
                </template>

                <template #footer="{ collapsed }">
                    <div class="flex w-full items-center gap-2">
                        <UAvatar :alt="user?.name" size="sm" />
                        <div v-if="!collapsed" class="min-w-0 flex-1">
                            <p class="truncate text-sm font-medium">{{ user?.name }}</p>
                            <p class="truncate text-xs text-muted">{{ $page.props.auth.role_name ?? user?.role }}</p>
                        </div>
                        <UButton
                            icon="i-lucide-log-out"
                            color="neutral"
                            variant="ghost"
                            :aria-label="t('Log out')"
                            @click="logout"
                        />
                    </div>
                </template>
            </UDashboardSidebar>

            <UDashboardPanel>
                <template #header>
                    <UDashboardNavbar :title="title">
                        <template #right>
                            <div id="admin-page-actions" class="flex items-center gap-2" />
                            <ModuleHeaderItems />
                            <SiteSwitcher />
                            <LanguageSwitcher />
                            <ThemeToggle />
                        </template>
                    </UDashboardNavbar>
                </template>

                <template #body>
                    <!-- The panel body is a flex column; without this wrapper, cards that clip their
                         overflow shrink to nothing on pages taller than the screen. -->
                    <div class="[view-transition-name:page]">
                        <UAlert
                            v-if="page.props.showcase"
                            icon="i-lucide-eye"
                            color="info"
                            variant="subtle"
                            :title="t(`Showcase: browse freely. Changes aren't saved.`)"
                            :description="t(`Everything here is made up, and every visitor sees the same data.`)"
                            class="mb-6"
                        />
                        <slot />
                    </div>
                </template>
            </UDashboardPanel>
        </UDashboardGroup>
    </UApp>
</template>
