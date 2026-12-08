<script setup lang="ts">
import Icon from '@/shared/components/Icon.vue';
import { router, usePage } from '@inertiajs/vue3';
import { Button } from '@/site/components/ui/button';
import { useI18n } from '@/shared/i18n';

const page = usePage();
const { t } = useI18n();
</script>

<template>
    <div
        v-if="page.props.impersonatedBy && page.props.auth.user"
        class="flex flex-wrap items-center justify-center gap-3 bg-amber-400 px-4 py-2 text-sm text-amber-950"
        role="status"
    >
        <Icon name="lucide:eye" class="size-4" />
        <span>
            {{
                t('You are viewing the site as :user (opened by :admin).', {
                    user: page.props.auth.user.name,
                    admin: page.props.impersonatedBy,
                })
            }}
        </span>
        <Button
            size="xs"
            variant="outline"
            class="border-amber-950/30 bg-amber-50"
            @click="router.post('/impersonate/stop')"
        >
            {{ t('Stop') }}
        </Button>
    </div>
</template>
