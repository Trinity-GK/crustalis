<script setup lang="ts">
import Icon from '@/shared/components/Icon.vue';
import { Link, usePage } from '@inertiajs/vue3';
import { computed } from 'vue';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { Alert, AlertDescription, AlertTitle } from '@/site/components/ui/alert';
import { Button } from '@/site/components/ui/button';
import { Card, CardDescription, CardHeader, CardTitle } from '@/site/components/ui/card';
import { useI18n } from '@/shared/i18n';

const { t } = useI18n();

defineProps<{ name: string }>();

const page = usePage();
const twoFactorOn = computed(() => Boolean(page.props.auth.user?.two_factor_confirmed_at));
// Staff viewing the site as this customer can't open account settings, so they aren't offered.
const impersonating = computed(() => Boolean(page.props.impersonatedBy));
// Empty unless they may open the admin.
const adminUrl = computed(() => page.props.links.admin);

// The profile and password pages are the accounts module's.
const shortcuts = computed(() => [
    ...(page.props.accountPages ? accountShortcuts() : []),
    {
        title: t(`Two-factor authentication`),
        description: t(`Add a code from your phone to every sign-in.`),
        href: '/settings/two-factor',
        icon: 'lucide:shield-check',
    },
]);

const accountShortcuts = () => [
    {
        title: t(`Profile`),
        description: t(`Your name and email address.`),
        href: '/settings/profile',
        icon: 'lucide:user-round',
    },
    {
        title: t(`Password`),
        description: t(`Change the password you sign in with.`),
        href: '/settings/password',
        icon: 'lucide:key-round',
    },
];
</script>

<template>
    <SiteLayout :title="t(`Dashboard`)" noindex>
        <h1 class="text-3xl font-semibold tracking-tight">{{ t(`Hello, :name`, { name }) }}</h1>
        <p class="mt-1 text-muted-foreground">{{ t(`Here's your account at a glance.`) }}</p>

        <Alert v-if="!twoFactorOn && !impersonating" class="mt-6">
            <Icon name="lucide:shield-alert" />
            <AlertTitle>{{ t(`Protect your account`) }}</AlertTitle>
            <AlertDescription>
                {{ t(`Two-factor authentication is off.`) }}
                <Link
                    prefetch
                    href="/settings/two-factor"
                    class="font-medium text-primary underline-offset-4 hover:underline"
                >
                    {{ t(`Turn it on`) }}
                </Link>
            </AlertDescription>
        </Alert>

        <p v-if="impersonating" class="mt-6 text-sm text-muted-foreground">
            {{ t(`Account settings are hidden while you view the site as this customer.`) }}
        </p>

        <div v-else class="mt-8 grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
            <Card v-for="shortcut in shortcuts" :key="shortcut.href" class="relative transition-shadow hover:shadow-md">
                <CardHeader>
                    <Icon :name="shortcut.icon" class="mb-2 size-5 text-primary" />
                    <CardTitle>
                        <Link prefetch :href="shortcut.href" class="after:absolute after:inset-0">{{
                            shortcut.title
                        }}</Link>
                    </CardTitle>
                    <CardDescription>{{ shortcut.description }}</CardDescription>
                </CardHeader>
            </Card>
        </div>

        <Button v-if="adminUrl" as-child variant="outline" class="mt-8">
            <a :href="`${adminUrl}/admin`"><Icon name="lucide:panels-top-left" /> {{ t(`Open the admin panel`) }}</a>
        </Button>
    </SiteLayout>
</template>
