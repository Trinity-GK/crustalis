<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import type { PluginSummary, SettingField } from '@/shared/types';

// What a plugin adds, to review before switching it on. Server side: modules/plugins/src/admin/plugins.rs.
const props = defineProps<{ plugin: PluginSummary; settingFields: SettingField[]; canInstall: boolean }>();

const { t } = useI18n();

function switchTo(enabled: boolean): void {
    router.put(`/admin/plugins/${props.plugin.id}/site`, { enabled }, { preserveScroll: true });
}

function remove(): void {
    if (window.confirm(t('Remove this plugin from every site, with its settings?'))) {
        router.delete(`/admin/plugins/${props.plugin.id}`);
    }
}
</script>

<template>
    <PageMeta :title="plugin.name" />
    <div class="max-w-3xl space-y-6">
        <div class="flex flex-wrap items-center gap-2">
            <UBadge
                :color="plugin.enabled ? 'success' : 'neutral'"
                variant="subtle"
                :label="plugin.enabled ? t('On for this site') : t('Off')"
            />
            <UBadge
                :color="plugin.signedBy ? 'neutral' : 'warning'"
                variant="subtle"
                :icon="plugin.signedBy ? 'i-lucide-badge-check' : 'i-lucide-shield-alert'"
                :label="plugin.signedBy ? t('Signed by :key…', { key: plugin.signedBy }) : t('Unsigned')"
            />
            <span class="text-sm text-muted">{{ plugin.key }} · {{ plugin.version }}</span>
        </div>
        <p v-if="plugin.description">{{ plugin.description }}</p>
        <p v-if="plugin.author || plugin.homepage" class="text-sm text-muted">
            {{ plugin.author }}
            <ULink v-if="plugin.homepage" :to="plugin.homepage" target="_blank">{{ plugin.homepage }}</ULink>
        </p>

        <div class="flex flex-wrap gap-2">
            <UButton
                v-if="!plugin.enabled"
                icon="i-lucide-power"
                :label="t('Switch on for this site')"
                @click="switchTo(true)"
            />
            <UButton
                v-else
                icon="i-lucide-power-off"
                color="neutral"
                variant="outline"
                :label="t('Switch off for this site')"
                @click="switchTo(false)"
            />
            <UButton
                v-if="settingFields.length"
                icon="i-lucide-sliders-horizontal"
                color="neutral"
                variant="outline"
                :label="t('Settings')"
                :to="`/admin/plugins/${plugin.id}/settings`"
            />
            <UButton
                v-if="canInstall"
                icon="i-lucide-trash-2"
                color="error"
                variant="ghost"
                :label="t('Remove')"
                @click="remove"
            />
        </div>

        <UCard>
            <template #header>
                <p class="font-medium text-highlighted">{{ t('What it adds') }}</p>
            </template>
            <dl class="space-y-4 text-sm">
                <div>
                    <dt class="font-medium">{{ t('Permissions') }}</dt>
                    <dd v-if="plugin.permissions.length === 0" class="text-muted">{{ t('None') }}</dd>
                    <dd v-for="permission in plugin.permissions" :key="permission.key">
                        {{ permission.label }} <code class="text-xs text-muted">{{ permission.key }}</code>
                    </dd>
                </div>
                <div>
                    <dt class="font-medium">{{ t('Settings') }}</dt>
                    <dd v-if="settingFields.length === 0" class="text-muted">{{ t('None') }}</dd>
                    <dd v-for="field in settingFields" :key="field.key">{{ field.label }}</dd>
                </div>
                <div>
                    <dt class="font-medium">{{ t('Page blocks') }}</dt>
                    <dd v-if="plugin.blocks.length === 0" class="text-muted">{{ t('None') }}</dd>
                    <dd v-for="block in plugin.blocks" :key="block.kind" class="mt-1">
                        {{ block.label }}
                        <pre class="mt-1 overflow-x-auto rounded bg-elevated p-2 text-xs">{{
                            '```' + block.kind + '\n' + block.example + (block.example ? '\n' : '') + '```'
                        }}</pre>
                    </dd>
                </div>
                <div>
                    <dt class="font-medium">{{ t('Sidebar links') }}</dt>
                    <dd v-if="plugin.links.length === 0" class="text-muted">{{ t('None') }}</dd>
                    <dd v-for="link in plugin.links" :key="link.key">
                        {{ link.label }} <code class="text-xs text-muted">{{ link.key }}</code>
                    </dd>
                </div>
                <div>
                    <dt class="font-medium">{{ t('Origins site pages may load from') }}</dt>
                    <dd v-if="plugin.origins.length === 0" class="text-muted">{{ t('None') }}</dd>
                    <dd v-for="origin in plugin.origins" :key="origin">
                        <code class="text-xs">{{ origin }}</code>
                    </dd>
                </div>
                <div>
                    <dt class="font-medium">{{ t('Translations') }}</dt>
                    <dd class="text-muted">{{ plugin.languages.length ? plugin.languages.join(', ') : t('None') }}</dd>
                </div>
            </dl>
        </UCard>
        <UButton :label="t('Back')" color="neutral" variant="outline" to="/admin/plugins" />
    </div>
</template>
