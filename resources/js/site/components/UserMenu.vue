<script setup lang="ts">
import Icon from '@/shared/components/Icon.vue';
import { Link, router, usePage } from '@inertiajs/vue3';
import { computed } from 'vue';
import { Avatar, AvatarFallback } from '@/site/components/ui/avatar';
import { Button } from '@/site/components/ui/button';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuLabel,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/site/components/ui/dropdown-menu';
import type { User } from '@/shared/types';
import { useI18n } from '@/shared/i18n';

const { t } = useI18n();

const props = defineProps<{ user: User }>();

const page = usePage();
const initials = computed(() =>
    props.user.name
        .split(/\s+/)
        .map((part) => part[0])
        .slice(0, 2)
        .join('')
        .toUpperCase(),
);
// Empty unless they may open the admin.
const adminUrl = computed(() => page.props.links.admin);
</script>

<template>
    <DropdownMenu>
        <DropdownMenuTrigger as-child>
            <Button variant="ghost" size="sm" class="gap-2 px-2">
                <Avatar class="size-7">
                    <AvatarFallback class="text-xs">{{ initials }}</AvatarFallback>
                </Avatar>
                <span class="hidden sm:inline">{{ user.name }}</span>
            </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" class="w-56">
            <DropdownMenuLabel class="font-normal">
                <p class="text-sm font-medium">{{ user.name }}</p>
                <p class="truncate text-xs text-muted-foreground">{{ user.email }}</p>
            </DropdownMenuLabel>
            <DropdownMenuSeparator />
            <DropdownMenuItem as-child>
                <Link prefetch href="/dashboard"><Icon name="lucide:layout-dashboard" /> {{ t(`Dashboard`) }}</Link>
            </DropdownMenuItem>
            <!-- Account settings are off limits while staff view the site as this customer. -->
            <template v-if="!page.props.impersonatedBy">
                <template v-if="page.props.accountPages">
                    <DropdownMenuItem as-child>
                        <Link prefetch href="/settings/profile"
                            ><Icon name="lucide:user-round" /> {{ t(`Profile`) }}</Link
                        >
                    </DropdownMenuItem>
                    <DropdownMenuItem as-child>
                        <Link prefetch href="/settings/password"
                            ><Icon name="lucide:key-round" /> {{ t(`Password`) }}</Link
                        >
                    </DropdownMenuItem>
                </template>
                <DropdownMenuItem as-child>
                    <Link prefetch href="/settings/two-factor"
                        ><Icon name="lucide:shield-check" /> {{ t(`Two-factor authentication`) }}</Link
                    >
                </DropdownMenuItem>
            </template>
            <template v-if="adminUrl">
                <DropdownMenuSeparator />
                <DropdownMenuItem as-child>
                    <a :href="`${adminUrl}/admin`"><Icon name="lucide:panels-top-left" /> {{ t(`Admin panel`) }}</a>
                </DropdownMenuItem>
            </template>
            <DropdownMenuSeparator />
            <DropdownMenuItem @select="router.post('/logout')"
                ><Icon name="lucide:log-out" /> {{ t(`Log out`) }}</DropdownMenuItem
            >
        </DropdownMenuContent>
    </DropdownMenu>
</template>
