<script setup lang="ts">
import { usePage } from '@inertiajs/vue3';
import PageMeta from '@/admin/components/PageMeta.vue';
import ExampleSource from '../../../components/ExampleSource.vue';
import RealtimeNotice from '../../../components/RealtimeNotice.vue';
import { usePresence } from '@/shared/realtime';
import type { SharedProps } from '@/shared/types';

// A presence channel: the server decides who may join and what others see of them (channels.rs),
// and usePresence keeps the list current as people arrive and leave.
const page = usePage<SharedProps>();
const { members, others } = usePresence('examples.lobby', page.props.auth.user?.id);
</script>

<template>
    <PageMeta title="Example: presence" />
    <div class="max-w-2xl">
        <RealtimeNotice />
        <UCard>
            <p class="mb-3 text-sm text-muted">On this page right now ({{ members.length }})</p>
            <ul class="space-y-2">
                <li v-for="member in members" :key="member.id" class="flex items-center gap-2">
                    <UAvatar :alt="member.name" size="sm" />
                    {{ member.name }}
                    <UBadge v-if="member.id === page.props.auth.user?.id" variant="subtle" color="neutral">you</UBadge>
                </li>
            </ul>
            <p class="mt-4 text-sm text-muted">
                {{
                    others.length
                        ? `${others.length} other ${others.length === 1 ? 'person is' : 'people are'} here.`
                        : 'Sign in as another staff member in a second browser to see them appear here.'
                }}
            </p>
        </UCard>
        <ExampleSource
            :files="[
                'modules/examples/src/lib.rs                  (channel.presence(&quot;examples.lobby&quot;, lobby))',
                'resources/js/shared/realtime.ts              (usePresence)',
                'modules/examples/resources/js/admin/pages/admin/examples/Presence.vue',
                'modules/pages/resources/js/admin/components/EditorPresence.vue (the same thing in the page editor)',
                'modules/co_editing/resources/js/admin/EditingSession.vue (whispers carrying cursors, named by the sender’s user id)',
            ]"
        />
    </div>
</template>
