<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { ref } from 'vue';
import { useI18n } from '@/shared/i18n';
import type { PluginMailSummary, PluginSummary, SettingField } from '@/shared/types';

// What a plugin adds, to review before switching it on. Server side: modules/plugins/src/admin/plugins.rs.
const props = defineProps<{
    plugin: PluginSummary;
    settingFields: SettingField[];
    pageFields: SettingField[];
    canInstall: boolean;
    mail: PluginMailSummary | null;
}>();

const { t } = useI18n();

const limits = useForm({ per_hour: props.mail?.perHour ?? 200, per_day: props.mail?.perDay ?? 1000 });

function saveLimits(): void {
    limits.put(`/admin/plugins/${props.plugin.id}/mail-limits`, { preserveScroll: true });
}

function recipientLabel(kind: string): string {
    const labels: Record<string, string> = {
        user: t('Users of this site, by account'),
        staff: t('Staff, by permission'),
        person: t('People an event was about, such as someone who wrote in'),
        setting: t('An address an admin types into its settings'),
        audience: t('Newsletter audiences (marketing templates only)'),
        address: t('Any address it chooses (transactional templates only)'),
    };
    return labels[kind] ?? kind;
}

const switching = ref(false);

function switchTo(enabled: boolean): void {
    router.put(
        `/admin/plugins/${props.plugin.id}/site`,
        { enabled },
        { preserveScroll: true, onStart: () => (switching.value = true), onFinish: () => (switching.value = false) },
    );
}

function eventLabel(event: string): string {
    const labels: Record<string, string> = {
        'page.created': t('When a page is created'),
        'page.updated': t('When a page is saved'),
        'page.deleted': t('When a page is deleted'),
        'page.went_live': t('When a page goes live'),
        'newsletter.campaign_sent': t('When a newsletter campaign is sent'),
        'comment.created': t('When someone comments'),
        'comment.approved': t('When a comment is approved'),
        'contact.received': t('When someone writes in through the contact form'),
        'form.submitted': t('When someone sends a form'),
        'user.registered': t('When someone signs up'),
        'user.verified': t('When someone confirms their email address'),
        'newsletter.confirmed': t('When someone confirms their newsletter subscription'),
        'newsletter.unsubscribed': t('When someone unsubscribes from the newsletter'),
    };
    return labels[event] ?? event;
}

function capabilityLabel(capability: string): string {
    switch (capability) {
        case 'records':
            return t('Keeps its own data on each site');
        case 'content':
            return t('Reads published pages, posts and entries');
        case 'people':
            return t('Hears events about people, with their names and what they sent, but never their address');
        case 'mail':
            return t(`Sends email from the site's templates`);
        case 'mail-anyone':
            return t('Sends email to any address it chooses');
        case 'defer':
            return t('Runs again later, up to 30 days ahead');
        case 'write':
            return t('Writes drafts as the person using it, by their role, and never publishes');
        case 'http':
            return t('Sends requests to');
        default:
            return capability;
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
                :label="plugin.enabled ? t('On for this site') : t('Installed, off on this site')"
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

        <UAlert
            v-if="plugin.enabled && settingFields.length"
            color="success"
            variant="subtle"
            icon="i-lucide-circle-check"
            :title="t('It’s on for this site.')"
            :description="t('Check its settings next, so it works the way you want.')"
            :actions="[
                {
                    label: t('Open its settings'),
                    to: `/admin/plugins/${plugin.id}/settings`,
                    color: 'neutral',
                    variant: 'outline',
                },
            ]"
        />
        <p v-if="!plugin.enabled" class="text-sm text-muted">
            {{ t('Read what it adds and what its code may do below; you can switch it on at the end.') }}
        </p>

        <div class="flex flex-wrap gap-2">
            <UButton
                v-if="plugin.enabled"
                icon="i-lucide-power-off"
                color="neutral"
                variant="outline"
                :label="t('Switch off for this site')"
                :loading="switching"
                @click="switchTo(false)"
            />
            <UButton
                v-for="screen in plugin.enabled ? (plugin.code?.screens ?? []) : []"
                :key="screen.key"
                :label="screen.label"
                icon="i-lucide-panel-top"
                color="neutral"
                variant="outline"
                :to="`/admin/plugins/${plugin.key}/screens${screen.key}`"
            />
            <UButton
                v-if="settingFields.length"
                icon="i-lucide-sliders-horizontal"
                color="neutral"
                variant="outline"
                :label="t('Settings')"
                :to="`/admin/plugins/${plugin.id}/settings`"
            />
            <ConfirmDelete
                v-if="canInstall"
                :url="`/admin/plugins/${plugin.id}`"
                :title="t('Remove :name?', { name: plugin.name })"
                :description="t('It is removed from every site, with its settings and the data it kept.')"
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
                    <dt class="font-medium">{{ t('Page fields') }}</dt>
                    <dd v-if="pageFields.length === 0" class="text-muted">{{ t('None') }}</dd>
                    <dd v-for="field in pageFields" :key="field.key">{{ field.label }}</dd>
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

        <UCard v-if="plugin.code">
            <template #header>
                <p class="font-medium text-highlighted">{{ t('What its code does') }}</p>
                <p class="text-sm text-muted">
                    {{ t('It runs in a sandbox with a time and memory limit, and can only use what is listed here.') }}
                </p>
            </template>
            <dl class="space-y-4 text-sm">
                <div>
                    <dt class="font-medium">{{ t('What it may use') }}</dt>
                    <dd v-if="plugin.code.capabilities.length === 0" class="text-muted">
                        {{ t('Nothing beyond its own settings') }}
                    </dd>
                    <dd
                        v-for="capability in plugin.code.capabilities"
                        :key="capability"
                        :class="{ 'font-medium text-error': capability === 'mail-anyone' }"
                    >
                        {{ capabilityLabel(capability) }}
                        <span v-if="capability === 'http'" class="text-muted">
                            <code v-for="host in plugin.code.hosts" :key="host" class="me-1 text-xs">{{ host }}</code>
                        </span>
                    </dd>
                </div>
                <div>
                    <dt class="font-medium">{{ t('Where it runs') }}</dt>
                    <dd v-if="plugin.blocks.length">{{ t('Renders its page blocks') }}</dd>
                    <dd v-if="plugin.code.checks">{{ t('Checks drafts before they are published') }}</dd>
                    <dd v-if="plugin.code.routes">
                        {{ t('Answers requests to') }} <code class="text-xs">{{ plugin.code.routes }}</code>
                    </dd>
                    <dd v-for="name in plugin.code.schedule" :key="name">
                        {{ name === 'hourly' ? t('Runs every hour') : t('Runs every day') }}
                    </dd>
                    <dd v-if="plugin.code.dashboard">{{ t('Shows a card on the overview') }}</dd>
                    <dd v-if="plugin.code.section">{{ t('Shows a section under pages on the site') }}</dd>
                    <dd v-for="event in plugin.code.events" :key="event">{{ eventLabel(event) }}</dd>
                </div>
                <div>
                    <dt class="font-medium">{{ t('Admin screens') }}</dt>
                    <dd v-if="plugin.code.screens.length === 0" class="text-muted">{{ t('None') }}</dd>
                    <dd v-for="screen in plugin.code.screens" :key="screen.key">
                        {{ screen.label }} <code class="text-xs">{{ screen.key }}</code>
                    </dd>
                </div>
                <div>
                    <dt class="font-medium">{{ t('AI tools') }}</dt>
                    <dd v-if="plugin.code.tools.length === 0" class="text-muted">{{ t('None') }}</dd>
                    <dd v-for="tool in plugin.code.tools" :key="tool.key">
                        <code class="text-xs">{{ tool.key }}</code> {{ tool.label }}
                    </dd>
                </div>
            </dl>
        </UCard>

        <UCard v-if="mail">
            <template #header>
                <p class="font-medium text-highlighted">{{ t('May send email') }}</p>
                <p class="text-sm text-muted">
                    {{
                        t(
                            `From the site's email templates, through the suppression list and the send log. No one gets more than :count a day from it.`,
                            { count: mail.perRecipient },
                        )
                    }}
                </p>
            </template>
            <dl class="space-y-4 text-sm">
                <div>
                    <dt class="font-medium">{{ t('Sends to') }}</dt>
                    <dd v-for="kind in mail.to" :key="kind" :class="{ 'font-medium text-error': kind === 'address' }">
                        {{ recipientLabel(kind) }}
                    </dd>
                </div>
                <div>
                    <dt class="font-medium">{{ t('In the last day') }}</dt>
                    <dd>
                        {{ t(':sent sent, :refused refused', { sent: mail.sentToday, refused: mail.refusedToday }) }}
                    </dd>
                </div>
            </dl>
            <form class="mt-4 flex flex-wrap items-end gap-3" @submit.prevent="saveLimits">
                <UFormField :label="t('Emails an hour')" :error="limits.errors.per_hour">
                    <UInput v-model="limits.per_hour" type="number" min="1" class="w-32" />
                </UFormField>
                <UFormField :label="t('Emails a day')" :error="limits.errors.per_day">
                    <UInput v-model="limits.per_day" type="number" min="1" class="w-32" />
                </UFormField>
                <UButton type="submit" :label="t('Save limits')" :loading="limits.processing" color="neutral" />
            </form>
        </UCard>
        <div class="flex flex-wrap gap-2">
            <UButton
                v-if="!plugin.enabled"
                icon="i-lucide-power"
                :label="t('Switch on for this site')"
                :loading="switching"
                @click="switchTo(true)"
            />
            <UButton :label="t('Back')" color="neutral" variant="outline" to="/admin/plugins" />
        </div>
    </div>
</template>
