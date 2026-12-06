<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import AppLayout from '@/layouts/AppLayout.vue';

defineProps<{ name: string }>();

const page = usePage();
</script>

<template>
    <AppLayout title="Dashboard">
        <div class="card">
            <h1 class="text-2xl font-semibold">Hello, {{ name }}</h1>
            <p class="mt-2 text-zinc-600">You're logged in.</p>

            <div class="mt-6 flex flex-wrap gap-3">
                <Link href="/settings/profile" class="btn-secondary">Edit profile</Link>
                <Link href="/settings/password" class="btn-secondary">Change password</Link>
                <Link href="/settings/two-factor" class="btn-secondary">
                    Two-factor authentication: {{ page.props.auth.user?.two_factor_confirmed_at ? 'on' : 'off' }}
                </Link>
                <Link v-if="page.props.auth.can.managePages" href="/admin" class="btn">Open admin panel</Link>
            </div>
        </div>
    </AppLayout>
</template>
