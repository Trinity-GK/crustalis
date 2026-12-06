<script setup lang="ts">
import { Head, Link, usePage } from '@inertiajs/vue3';
import { computed } from 'vue';

defineProps<{ title?: string }>();

const page = usePage();
const user = computed(() => page.props.auth.user);
const can = computed(() => page.props.auth.can);
const toast = computed(() => page.flash.toast);
</script>

<template>
    <Head :title="title" />

    <div class="min-h-screen bg-zinc-50 text-zinc-900">
        <header class="border-b border-zinc-200 bg-white">
            <nav class="mx-auto flex max-w-6xl flex-wrap items-center gap-x-6 gap-y-2 px-4 py-3">
                <Link href="/" class="font-semibold">{{ page.props.appName }}</Link>

                <template v-if="user">
                    <Link href="/dashboard" class="text-sm text-zinc-600 hover:text-zinc-900">Dashboard</Link>
                    <Link v-if="can.managePages" href="/admin" class="text-sm text-zinc-600 hover:text-zinc-900">
                        Admin
                    </Link>
                </template>

                <div class="ml-auto flex items-center gap-4 text-sm">
                    <template v-if="user">
                        <Link href="/settings/profile" class="text-zinc-600 hover:text-zinc-900">{{ user.name }}</Link>
                        <Link href="/logout" method="post" as="button" class="text-zinc-600 hover:text-zinc-900">
                            Log out
                        </Link>
                    </template>
                    <template v-else>
                        <Link href="/login" class="text-zinc-600 hover:text-zinc-900">Log in</Link>
                        <Link v-if="page.props.canRegister" href="/register" class="btn">Register</Link>
                    </template>
                </div>
            </nav>
        </header>

        <main class="mx-auto max-w-6xl px-4 py-8">
            <div
                v-if="toast || page.props.status"
                role="status"
                class="mb-6 rounded-md border border-green-200 bg-green-50 px-4 py-3 text-sm text-green-800"
            >
                {{ toast ?? page.props.status }}
            </div>

            <slot />
        </main>
    </div>
</template>
