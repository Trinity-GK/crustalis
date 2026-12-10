<script setup lang="ts">
import Icon from '@/shared/components/Icon.vue';
import { Link, router, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import ConsentBanner from '@/site/components/ConsentBanner.vue';
import FlashMessage from '@/site/components/FlashMessage.vue';
import ImpersonationBanner from '@/site/components/ImpersonationBanner.vue';
import LanguageSwitcher from '@/site/components/LanguageSwitcher.vue';
import ThemeToggle from '@/site/components/ThemeToggle.vue';
import MenuLink from '@/site/components/MenuLink.vue';
import SeoHead from '@/site/components/SeoHead.vue';
import UserMenu from '@/site/components/UserMenu.vue';
import { Button } from '@/site/components/ui/button';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/site/components/ui/dropdown-menu';
import { Separator } from '@/site/components/ui/separator';
import { Sheet, SheetContent, SheetHeader, SheetTitle, SheetTrigger } from '@/site/components/ui/sheet';
import { useI18n } from '@/shared/i18n';
import type { MenuLink as MenuLinkData, SiteMenus } from '@/shared/types';

defineProps<{
    title?: string;
    description?: string | null;
    noindex?: boolean;
    type?: 'website' | 'article';
    /** The link-preview image; the site's card when not given. */
    image?: string;
}>();

const page = usePage();
const { t } = useI18n();
const user = computed(() => page.props.auth.user);
const menuOpen = ref(false);

function openConsent(): void {
    window.dispatchEvent(new Event('consent:open'));
}

// The main menu from the menus module (Admin → Menus), or a Home link without it or until it has items.
// The search module's page (/search), while it's on.
const hasSearch = computed(() => Boolean(page.props.modules.search));
const menus = computed(() => page.props.modules.menus as SiteMenus | undefined);
const navigation = computed<MenuLinkData[]>(() =>
    menus.value?.main.length
        ? menus.value.main
        : [{ label: t('Home'), url: '/', external: false, newTab: false, icon: null, children: [] }],
);
// The footer lists submenus inline, after their parent.
const footerLinks = computed(() => (menus.value?.footer ?? []).flatMap((link) => [link, ...link.children]));

function isActive(link: MenuLinkData): boolean {
    if (link.external) return false;
    return link.url === '/' ? page.url === '/' : page.url.startsWith(link.url) || link.children.some(isActive);
}

router.on('navigate', () => (menuOpen.value = false));
</script>

<template>
    <SeoHead :title="title" :description="description" :noindex="noindex" :type="type" :image="image" />

    <div class="flex min-h-screen flex-col" :lang="page.props.locale">
        <ImpersonationBanner />

        <header class="sticky top-0 z-40 border-b bg-background/80 backdrop-blur">
            <div class="mx-auto flex h-14 max-w-6xl items-center gap-6 px-4">
                <Link prefetch href="/" class="font-semibold tracking-tight">{{ page.props.appName }}</Link>

                <nav class="hidden items-center gap-1 md:flex">
                    <template v-for="item in navigation" :key="item.url">
                        <DropdownMenu v-if="item.children.length">
                            <DropdownMenuTrigger as-child>
                                <Button
                                    variant="ghost"
                                    size="sm"
                                    :class="isActive(item) ? 'text-foreground' : 'text-muted-foreground'"
                                >
                                    <Icon v-if="item.icon" :name="item.icon" class="size-4" />
                                    {{ item.label }} <Icon name="lucide:chevron-down" class="size-3.5" />
                                </Button>
                            </DropdownMenuTrigger>
                            <DropdownMenuContent align="start" class="min-w-48">
                                <DropdownMenuItem as-child><MenuLink :link="item" /></DropdownMenuItem>
                                <DropdownMenuSeparator />
                                <DropdownMenuItem v-for="child in item.children" :key="child.url" as-child>
                                    <MenuLink :link="child" />
                                </DropdownMenuItem>
                            </DropdownMenuContent>
                        </DropdownMenu>
                        <Button
                            v-else
                            as-child
                            variant="ghost"
                            size="sm"
                            :class="isActive(item) ? 'text-foreground' : 'text-muted-foreground'"
                        >
                            <MenuLink :link="item" />
                        </Button>
                    </template>
                </nav>

                <div class="ml-auto hidden items-center gap-2 md:flex">
                    <Button v-if="hasSearch" as-child variant="ghost" size="icon" :aria-label="t('Search')">
                        <Link prefetch href="/search"><Icon name="lucide:search" class="size-4" /></Link>
                    </Button>
                    <LanguageSwitcher />
                    <ThemeToggle />
                    <UserMenu v-if="user" :user="user" />
                    <template v-else>
                        <Button as-child variant="ghost" size="sm"
                            ><Link prefetch href="/login">{{ t('Log in') }}</Link></Button
                        >
                        <Button v-if="page.props.canRegister" as-child size="sm">
                            <Link prefetch href="/register">{{ t('Create account') }}</Link>
                        </Button>
                    </template>
                </div>

                <Sheet v-model:open="menuOpen">
                    <SheetTrigger as-child>
                        <Button variant="ghost" size="icon" class="ml-auto md:hidden" :aria-label="t('Open menu')">
                            <Icon name="lucide:menu" />
                        </Button>
                    </SheetTrigger>
                    <SheetContent side="right" class="w-72">
                        <SheetHeader>
                            <SheetTitle>{{ page.props.appName }}</SheetTitle>
                        </SheetHeader>
                        <nav class="grid gap-1 px-4">
                            <template v-for="item in navigation" :key="item.url">
                                <Button as-child variant="ghost" class="justify-start">
                                    <MenuLink :link="item" />
                                </Button>
                                <Button
                                    v-for="child in item.children"
                                    :key="child.url"
                                    as-child
                                    variant="ghost"
                                    class="justify-start pl-8 text-muted-foreground"
                                >
                                    <MenuLink :link="child" />
                                </Button>
                            </template>
                            <Button v-if="hasSearch" as-child variant="ghost" class="justify-start">
                                <Link prefetch href="/search"
                                    ><Icon name="lucide:search" class="size-4" /> {{ t('Search') }}</Link
                                >
                            </Button>
                            <Separator class="my-2" />
                            <template v-if="user">
                                <Button as-child variant="ghost" class="justify-start">
                                    <Link prefetch href="/dashboard">{{ t('Dashboard') }}</Link>
                                </Button>
                                <Button
                                    v-if="!page.props.impersonatedBy"
                                    as-child
                                    variant="ghost"
                                    class="justify-start"
                                >
                                    <Link prefetch href="/settings/profile">{{ t('Account settings') }}</Link>
                                </Button>
                                <Button variant="ghost" class="justify-start" @click="router.post('/logout')">
                                    {{ t('Log out') }}
                                </Button>
                            </template>
                            <template v-else>
                                <Button as-child variant="ghost" class="justify-start">
                                    <Link prefetch href="/login">{{ t('Log in') }}</Link>
                                </Button>
                                <Button v-if="page.props.canRegister" as-child class="justify-start">
                                    <Link prefetch href="/register">{{ t('Create account') }}</Link>
                                </Button>
                            </template>
                            <Separator class="my-2" />
                            <LanguageSwitcher />
                            <ThemeToggle />
                        </nav>
                    </SheetContent>
                </Sheet>
            </div>
        </header>

        <main class="mx-auto w-full max-w-6xl flex-1 px-4 py-10 [view-transition-name:page]">
            <FlashMessage class="mb-6" />
            <slot />
        </main>

        <footer class="border-t">
            <div
                class="mx-auto flex max-w-6xl flex-col gap-2 px-4 py-6 text-sm text-muted-foreground sm:flex-row sm:justify-between"
            >
                <span>© {{ new Date().getFullYear() }} {{ page.props.appName }}</span>
                <nav v-if="footerLinks.length" class="flex flex-wrap gap-x-4 gap-y-1">
                    <MenuLink v-for="item in footerLinks" :key="item.url" :link="item" class="hover:text-foreground" />
                </nav>
                <span v-if="page.props.site.footerText">{{ page.props.site.footerText }}</span>
                <a
                    v-if="page.props.site.contactEmail"
                    :href="`mailto:${page.props.site.contactEmail}`"
                    class="hover:text-foreground"
                >
                    {{ page.props.site.contactEmail }}
                </a>
                <button
                    v-if="page.props.consent"
                    type="button"
                    class="text-left hover:text-foreground"
                    @click="openConsent"
                >
                    {{ t('Privacy choices') }}
                </button>
            </div>
        </footer>

        <ConsentBanner />
    </div>
</template>
