<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import type { PluginSummary } from '@/shared/types';

// Server side: modules/plugins/src/admin/plugins.rs.
defineProps<{
    installed: PluginSummary[];
    canInstall: boolean;
    allowUnsigned: boolean;
    trustsKeys: boolean;
}>();

const { t } = useI18n();
const form = useForm({ file: null as File | null });

function upload(): void {
    form.post('/admin/plugins', { forceFormData: true, onSuccess: () => form.reset() });
}
</script>

<template>
    <PageMeta :title="t('Plugins')" />
    <p class="mb-4 max-w-3xl text-sm text-muted">
        {{
            t(
                'Plugins add settings, permissions, page blocks, sidebar links and translations without rebuilding the site. They run no code: everything they add is data the CMS checks. Install one for every site, then switch it on where you want it.',
            )
        }}
    </p>

    <UCard v-if="canInstall" class="mb-6">
        <form class="space-y-4" @submit.prevent="upload">
            <UFormField :error="form.errors.file">
                <UFileUpload
                    v-model="form.file"
                    layout="list"
                    :file-image="false"
                    accept=".cmsplugin,.zip"
                    icon="i-lucide-package-plus"
                    :label="t('Drop a plugin package here or click to choose')"
                    :description="t('A .cmsplugin file, up to 5 MB. Uploading a newer version updates the plugin.')"
                    class="w-full"
                />
            </UFormField>
            <UAlert
                v-if="allowUnsigned"
                color="warning"
                variant="subtle"
                icon="i-lucide-shield-alert"
                :title="
                    t('Unsigned plugins are accepted (PLUGINS_ALLOW_UNSIGNED). Only use this while writing plugins.')
                "
            />
            <UAlert
                v-else-if="!trustsKeys"
                color="neutral"
                variant="subtle"
                icon="i-lucide-key-round"
                :title="
                    t(
                        'No signing keys are trusted yet: add the publisher key to PLUGINS_TRUSTED_KEYS to install their plugins.',
                    )
                "
            />
            <UButton type="submit" :loading="form.processing" :disabled="!form.file" :label="t('Install')" />
        </form>
    </UCard>

    <UCard v-if="installed.length === 0">
        <p class="text-sm text-muted">
            {{
                canInstall
                    ? t('No plugins are installed. Drop a .cmsplugin package above to add one.')
                    : t('No plugins are installed.')
            }}
        </p>
    </UCard>
    <div v-else class="grid gap-4 md:grid-cols-2">
        <UCard v-for="plugin in installed" :key="plugin.id">
            <div class="flex items-start justify-between gap-3">
                <div>
                    <ULink :to="`/admin/plugins/${plugin.id}`" class="font-medium text-highlighted">
                        {{ plugin.name }}
                    </ULink>
                    <p class="text-xs text-muted">{{ plugin.key }} · {{ plugin.version }}</p>
                </div>
                <div class="flex shrink-0 gap-1">
                    <UBadge v-if="plugin.code" color="info" variant="subtle" icon="i-lucide-cpu" :label="t('Code')" />
                    <UBadge
                        :color="plugin.enabled ? 'success' : 'neutral'"
                        variant="subtle"
                        :label="plugin.enabled ? t('On for this site') : t('Installed, off on this site')"
                    />
                </div>
            </div>
            <p v-if="plugin.description" class="mt-2 text-sm">{{ plugin.description }}</p>
            <div v-if="plugin.enabled && plugin.code?.screens.length" class="mt-2 flex flex-wrap gap-1">
                <UButton
                    v-for="screen in plugin.code.screens"
                    :key="screen.key"
                    :label="screen.label"
                    icon="i-lucide-panel-top"
                    size="xs"
                    color="neutral"
                    variant="outline"
                    :to="`/admin/plugins/${plugin.key}/screens${screen.key}`"
                />
            </div>
            <p class="mt-2 text-xs text-muted">
                {{
                    t(':permissions permissions, :settings settings, :blocks blocks, :links links', {
                        permissions: plugin.permissions.length,
                        settings: plugin.settings,
                        blocks: plugin.blocks.length,
                        links: plugin.links.length,
                    })
                }}
            </p>
        </UCard>
    </div>
</template>
