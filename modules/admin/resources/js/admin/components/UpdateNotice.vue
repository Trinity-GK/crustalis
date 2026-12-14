<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { ref } from 'vue';
import LocalTime from '@/shared/components/LocalTime.vue';
import Placeholders from '@/shared/components/Placeholders.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { UpdateStatus } from '@/shared/types';

// What the daily release check found (src/support/updates.rs). `short` is the overview's version:
// just the news and a link to Admin → System, where the rest is.
const props = defineProps<{ status: UpdateStatus; short?: boolean }>();

const { t } = useI18n();
const checking = ref(false);

function checkNow(): void {
    router.post(
        route('admin.update_checks.store'),
        {},
        { preserveScroll: true, onStart: () => (checking.value = true), onFinish: () => (checking.value = false) },
    );
}

const releaseNotes = () =>
    props.status.latest?.url
        ? [
              {
                  label: t('What’s new'),
                  icon: 'i-lucide-external-link',
                  to: props.status.latest.url,
                  target: '_blank',
                  color: 'neutral' as const,
                  variant: 'outline' as const,
              },
          ]
        : [];
</script>

<template>
    <UAlert
        v-if="short && status.available && status.latest"
        :color="status.major ? 'warning' : 'info'"
        variant="subtle"
        icon="i-lucide-circle-arrow-up"
        :title="t('Crustalis :version is out', { version: status.latest.version })"
        :description="
            t('This site runs :current. Admin → System has the release notes and how to update.', {
                current: status.current,
            })
        "
        :actions="[{ label: t('Open System'), to: '/admin/system', color: 'neutral', variant: 'outline' }]"
    />

    <UCard v-else-if="!short">
        <template #header>
            <div class="flex flex-wrap items-center justify-between gap-2">
                <div>
                    <p class="font-medium text-highlighted">{{ t('Updates') }}</p>
                    <p class="text-sm text-muted">
                        {{ t('This site runs Crustalis :current.', { current: status.current }) }}
                    </p>
                </div>
                <UButton
                    :label="t('Check now')"
                    icon="i-lucide-refresh-cw"
                    color="neutral"
                    variant="outline"
                    size="sm"
                    :loading="checking"
                    @click="checkNow"
                />
            </div>
        </template>

        <div class="space-y-3 text-sm">
            <UAlert
                v-if="status.available && status.latest"
                :color="status.major ? 'warning' : 'info'"
                variant="subtle"
                icon="i-lucide-circle-arrow-up"
                :title="status.latest.name"
                :actions="releaseNotes()"
            >
                <template #description>
                    <p>
                        <Placeholders v-if="status.latest.publishedAt" :text="t('Released :date.')">
                            <template #date>
                                <LocalTime :value="status.latest.publishedAt" :options="{ dateStyle: 'medium' }" />
                            </template>
                        </Placeholders>
                        {{
                            status.major
                                ? t('A new major version: read its upgrade notes before updating.')
                                : t('Read its upgrade notes, then update.')
                        }}
                    </p>
                    <p class="mt-2">
                        <Placeholders
                            :text="
                                t(
                                    'In the site’s repository, run :command to bring it in, then deploy as usual. Back up first: migrations only go forward.',
                                )
                            "
                        >
                            <template #command><code>npm run cms:update</code></template>
                        </Placeholders>
                    </p>
                </template>
            </UAlert>
            <p v-else-if="status.latest" class="flex items-center gap-2 text-success">
                <UIcon name="i-lucide-circle-check" class="size-4" />
                {{ t('This is the newest release.') }}
            </p>

            <UAlert
                v-if="status.error"
                color="warning"
                variant="subtle"
                icon="i-lucide-cloud-off"
                :title="t('The last check didn’t work.')"
                :description="t(status.error)"
            />

            <p class="text-xs text-muted">
                <Placeholders v-if="status.checkedAt" :text="t('Checked :date, and every day.')">
                    <template #date>
                        <LocalTime :value="status.checkedAt" :options="{ dateStyle: 'medium', timeStyle: 'short' }" />
                    </template>
                </Placeholders>
                <template v-else>{{ t('Not checked yet. The site asks every day, or press Check now.') }}</template>
                {{ t('Staff who look after the system get a notice when a release is out.') }}
            </p>
        </div>
    </UCard>
</template>
