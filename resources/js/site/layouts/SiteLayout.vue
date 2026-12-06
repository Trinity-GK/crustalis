<script setup lang="ts">
import { Menu } from '@lucide/vue';
import { Head, Link, router, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import FlashMessage from '@/site/components/FlashMessage.vue';
import UserMenu from '@/site/components/UserMenu.vue';
import { Button } from '@/site/components/ui/button';
import { Separator } from '@/site/components/ui/separator';
import { Sheet, SheetContent, SheetHeader, SheetTitle, SheetTrigger } from '@/site/components/ui/sheet';

defineProps<{ title?: string }>();

const page = usePage();
const user = computed(() => page.props.auth.user);
const menuOpen = ref(false);

const navigation = [{ label: 'Home', href: '/' }];

function isActive(href: string): boolean {
    return href === '/' ? page.url === '/' : page.url.startsWith(href);
}

router.on('navigate', () => (menuOpen.value = false));
</script>

<template>
    <Head :title="title" />

    <div class="flex min-h-screen flex-col">
        <header class="sticky top-0 z-40 border-b bg-background/80 backdrop-blur">
            <div class="mx-auto flex h-14 max-w-6xl items-center gap-6 px-4">
                <Link href="/" class="font-semibold tracking-tight">{{ page.props.appName }}</Link>

                <nav class="hidden items-center gap-1 md:flex">
                    <Button
                        v-for="item in navigation"
                        :key="item.href"
                        as-child
                        variant="ghost"
                        size="sm"
                        :class="isActive(item.href) ? 'text-foreground' : 'text-muted-foreground'"
                    >
                        <Link :href="item.href">{{ item.label }}</Link>
                    </Button>
                </nav>

                <div class="ml-auto hidden items-center gap-2 md:flex">
                    <UserMenu v-if="user" :user="user" />
                    <template v-else>
                        <Button as-child variant="ghost" size="sm"><Link href="/login">Log in</Link></Button>
                        <Button v-if="page.props.canRegister" as-child size="sm">
                            <Link href="/register">Create account</Link>
                        </Button>
                    </template>
                </div>

                <Sheet v-model:open="menuOpen">
                    <SheetTrigger as-child>
                        <Button variant="ghost" size="icon" class="ml-auto md:hidden" aria-label="Open menu">
                            <Menu />
                        </Button>
                    </SheetTrigger>
                    <SheetContent side="right" class="w-72">
                        <SheetHeader>
                            <SheetTitle>{{ page.props.appName }}</SheetTitle>
                        </SheetHeader>
                        <nav class="grid gap-1 px-4">
                            <Button
                                v-for="item in navigation"
                                :key="item.href"
                                as-child
                                variant="ghost"
                                class="justify-start"
                            >
                                <Link :href="item.href">{{ item.label }}</Link>
                            </Button>
                            <Separator class="my-2" />
                            <template v-if="user">
                                <Button as-child variant="ghost" class="justify-start">
                                    <Link href="/dashboard">Dashboard</Link>
                                </Button>
                                <Button as-child variant="ghost" class="justify-start">
                                    <Link href="/settings/profile">Account settings</Link>
                                </Button>
                                <Button variant="ghost" class="justify-start" @click="router.post('/logout')">
                                    Log out
                                </Button>
                            </template>
                            <template v-else>
                                <Button as-child variant="ghost" class="justify-start">
                                    <Link href="/login">Log in</Link>
                                </Button>
                                <Button v-if="page.props.canRegister" as-child class="justify-start">
                                    <Link href="/register">Create account</Link>
                                </Button>
                            </template>
                        </nav>
                    </SheetContent>
                </Sheet>
            </div>
        </header>

        <main class="mx-auto w-full max-w-6xl flex-1 px-4 py-10">
            <FlashMessage class="mb-6" />
            <slot />
        </main>

        <footer class="border-t">
            <div class="mx-auto max-w-6xl px-4 py-6 text-sm text-muted-foreground">
                © {{ new Date().getFullYear() }} {{ page.props.appName }}
            </div>
        </footer>
    </div>
</template>
