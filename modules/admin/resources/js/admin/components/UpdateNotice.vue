<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import ReleaseNotes from '@/admin/components/ReleaseNotes.vue';
import LocalTime from '@/shared/components/LocalTime.vue';
import Placeholders from '@/shared/components/Placeholders.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { UpdateStatus } from '@/shared/types';

// What the daily release check found (src/support/updates.rs): the releases since this site's
// version, their notes, and what they change for this site. `short` is the overview's version: just
// the news, in a line on what it touches, and a link to Admin → System, where the rest is.
const props = defineProps<{ status: UpdateStatus; short?: boolean }>();

const { t } = useI18n();
const checking = ref(false);

function checkNow(): void {
    router.post(
        route('admin.update_checks.store'),
        {},
        {
            preserveScroll: true,
            onStart: () => (checking.value = true),
            onFinish: () => (checking.value = false),
        },
    );
}

const impact = computed(() => props.status.impact);
const migrations = computed(() =>
    [...(impact.value?.core ? [impact.value.core] : []), ...(impact.value?.modules ?? [])].flatMap((part) =>
        part.migrations.map((name) => ({ name, module: part.name })),
    ),
);
const names = (list: string[]) => list.join(', ');
const changedHere = computed(() =>
    [
        impact.value?.modules.length
            ? t('It changes these modules of this site: :modules.', {
                  modules: names(impact.value.modules.map((part) => part.name)),
              })
            : '',
        impact.value?.core ? t('It changes the CMS core, which every site has.') : '',
    ]
        .filter(Boolean)
        .join(' '),
);

// The overview's line: which of the site's modules it changes, and whether it needs anything.
const shortImpact = computed(() => {
    const found = impact.value;
    if (!found) return '';
    const parts = [];
    // A long list says less than its length.
    if (found.modules.length > 4)
        parts.push(t('It changes :count of this site’s modules.', { count: found.modules.length }));
    else if (found.modules.length)
        parts.push(t('It changes :modules here.', { modules: names(found.modules.map((part) => part.name)) }));
    parts.push(
        found.upgradeNotes
            ? t('Upgrade notes for this site: :count.', { count: found.upgradeNotes })
            : t('No upgrade notes for this site.'),
    );
    return parts.join(' ');
});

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
            [
                t('This site runs :current. Admin → System has the release notes and how to update.', {
                    current: status.current,
                }),
                shortImpact,
            ]
                .filter(Boolean)
                .join(' ')
        "
        :actions="[
            {
                label: t('Open System'),
                to: '/admin/system',
                color: 'neutral',
                variant: 'outline',
            },
        ]"
    />

    <UCard v-else-if="!short">
        <template #header>
            <div class="flex flex-wrap items-center justify-between gap-2">
                <div>
                    <p class="font-medium text-highlighted">{{ t('Updates') }}</p>
                    <p class="text-sm text-muted">
                        {{
                            t('This site runs Crustalis :current.', {
                                current: status.current,
                            })
                        }}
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
            <div v-if="status.available && impact" class="space-y-2 rounded-md border border-default p-3">
                <p class="font-medium text-highlighted">
                    {{ t('What updating means for this site') }}
                </p>
                <ul class="space-y-2">
                    <li v-if="impact.modules.length || impact.core" class="flex gap-2">
                        <UIcon name="i-lucide-blocks" class="mt-0.5 size-4 shrink-0 text-muted" />
                        <span>{{ changedHere }}</span>
                    </li>
                    <li v-if="migrations.length" class="flex gap-2">
                        <UIcon name="i-lucide-database" class="mt-0.5 size-4 shrink-0 text-muted" />
                        <span>
                            {{ t('It changes the database. The migrations run with the deploy:') }}
                            <span v-for="(migration, index) in migrations" :key="index">
                                <code class="text-xs">{{ migration.name }}</code>
                                <span class="text-muted"> ({{ migration.module || t('core') }})</span
                                >{{ index < migrations.length - 1 ? ', ' : '.' }}
                            </span>
                        </span>
                    </li>
                    <li v-for="setting in impact.settings" :key="setting.name" class="flex gap-2">
                        <UIcon name="i-lucide-settings-2" class="mt-0.5 size-4 shrink-0 text-muted" />
                        <Placeholders
                            :text="
                                setting.set
                                    ? t('New setting :name, already set here.')
                                    : setting.optional
                                      ? t('New setting :name, which you may leave unset.')
                                      : t('New setting :name, not set here: check the upgrade notes for its value.')
                            "
                        >
                            <template #name><code class="text-xs">{{ setting.name }}</code></template>
                        </Placeholders>
                    </li>
                    <li v-if="impact.newModules.length" class="flex gap-2">
                        <UIcon name="i-lucide-package-plus" class="mt-0.5 size-4 shrink-0 text-muted" />
                        <Placeholders
                            :text="t('New modules, which an update doesn’t add: :modules. Add one with :command.')"
                        >
                            <template #modules>{{ names(impact.newModules) }}</template>
                            <template #command><code class="text-xs">npm run module:add &lt;name&gt;</code></template>
                        </Placeholders>
                    </li>
                    <li class="flex gap-2">
                        <UIcon
                            :name="impact.upgradeNotes ? 'i-lucide-triangle-alert' : 'i-lucide-circle-check'"
                            class="mt-0.5 size-4 shrink-0"
                            :class="impact.upgradeNotes ? 'text-warning' : 'text-success'"
                        />
                        <span>
                            {{
                                impact.upgradeNotes
                                    ? t('Upgrade notes for this site: :count. They’re marked below.', {
                                          count: impact.upgradeNotes,
                                      })
                                    : t('No upgrade notes for this site: updating needs nothing else from you.')
                            }}
                        </span>
                    </li>
                    <li class="flex gap-2 text-muted">
                        <UIcon name="i-lucide-git-merge" class="mt-0.5 size-4 shrink-0" />
                        <Placeholders
                            :text="
                                t(
                                    'If you changed the CMS’s own files, :command lists those the update changes too before it merges.',
                                )
                            "
                        >
                            <template #command><code class="text-xs">npm run cms:update</code></template>
                        </Placeholders>
                    </li>
                    <li v-if="impact.elsewhere.length" class="flex gap-2 text-muted">
                        <UIcon name="i-lucide-eye-off" class="mt-0.5 size-4 shrink-0" />
                        <span>{{
                            t('It also changes modules this site doesn’t have: :modules.', {
                                modules: names(impact.elsewhere),
                            })
                        }}</span>
                    </li>
                </ul>
                <p v-if="!impact.compared" class="text-xs text-muted">
                    {{ t('The code couldn’t be compared with this version, so this goes by the release notes alone.') }}
                </p>
                <p v-else-if="!impact.complete" class="text-xs text-muted">
                    {{ t('The release changes more files than could be listed, so this may leave some out.') }}
                </p>
            </div>

            <div v-if="status.available && status.releases.length" class="space-y-6 border-t border-default pt-4">
                <ReleaseNotes v-for="release in status.releases" :key="release.version" :release="release" />
            </div>

            <p v-else-if="status.latest && !status.available" class="flex items-center gap-2 text-success">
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
