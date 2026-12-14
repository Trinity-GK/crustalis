<script setup lang="ts">
import PageMeta from '@/admin/components/PageMeta.vue';
import type { InstalledModule } from '@/shared/types';
import { useI18n } from '@/shared/i18n';

defineProps<{ installed: InstalledModule[] }>();

const { t } = useI18n();

function levelColor(level: string): 'error' | 'warning' | 'neutral' {
    return level === 'error' ? 'error' : level === 'warning' ? 'warning' : 'neutral';
}
</script>

<template>
    <PageMeta :title="t('Modules')" />
    <p class="mb-4 text-sm text-muted">
        {{
            t(
                'Modules are added and removed with npm run module:add and npm run module:remove, then a rebuild. This page only reports on them.',
            )
        }}
    </p>
    <p v-if="!installed.length" class="text-sm text-muted">{{ t('No modules are installed.') }}</p>
    <div class="grid gap-4">
        <UCard v-for="module in installed" :key="module.name">
            <template #header>
                <div class="flex flex-wrap items-center gap-2">
                    <p class="font-medium text-highlighted">{{ module.title }}</p>
                    <UBadge :color="module.enabled ? 'success' : 'neutral'" variant="subtle">
                        {{ module.enabled ? t('On') : t('Off') }}
                    </UBadge>
                    <span class="text-sm text-muted">
                        {{ t('Version :version, for CMS :cms', { version: module.version, cms: module.cms }) }}
                    </span>
                    <UButton
                        v-if="module.hasSettings"
                        class="ms-auto"
                        size="sm"
                        variant="outline"
                        icon="i-lucide-settings"
                        :label="t('Settings')"
                        :to="`/admin/settings/modules/${module.name}`"
                    />
                </div>
                <p class="mt-1 text-sm text-muted">{{ module.description }}</p>
            </template>
            <dl class="grid gap-3 text-sm sm:grid-cols-2">
                <div>
                    <dt class="font-medium text-highlighted">{{ t('Switched on by') }}</dt>
                    <dd class="text-muted">
                        <code v-for="name in module.env" :key="name" class="me-2">{{ name }}</code>
                        <span v-if="!module.env.length">{{ t('Always on') }}</span>
                    </dd>
                </div>
                <div>
                    <dt class="font-medium text-highlighted">{{ t('Tables') }}</dt>
                    <dd class="text-muted">
                        <code v-for="table in module.tables" :key="table" class="me-2">{{ table }}</code>
                        <span v-if="!module.tables.length">{{ t('None') }}</span>
                    </dd>
                </div>
                <div>
                    <dt class="font-medium text-highlighted">{{ t('Permissions') }}</dt>
                    <dd class="text-muted">
                        <ul v-if="module.permissions.length">
                            <li v-for="permission in module.permissions" :key="permission.key">
                                {{ permission.label }} <code>{{ permission.key }}</code>
                            </li>
                        </ul>
                        <span v-else>{{ t('None') }}</span>
                    </dd>
                </div>
                <div>
                    <dt class="font-medium text-highlighted">{{ t('Checks') }}</dt>
                    <dd class="text-muted">
                        <ul v-if="module.checks.length" class="grid gap-1">
                            <li v-for="(check, index) in module.checks" :key="index" class="flex items-start gap-2">
                                <UBadge :color="levelColor(check.level)" variant="subtle">
                                    {{
                                        check.level === 'error'
                                            ? t('Error')
                                            : check.level === 'warning'
                                              ? t('Warning')
                                              : t('Note')
                                    }}
                                </UBadge>
                                <span>{{ check.message }}</span>
                            </li>
                        </ul>
                        <span v-else>{{ t('No problems found.') }}</span>
                    </dd>
                </div>
            </dl>
        </UCard>
    </div>
</template>
