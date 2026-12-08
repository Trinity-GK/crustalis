<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { computed } from 'vue';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { Badge } from '@/site/components/ui/badge';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/site/components/ui/card';
import { useI18n } from '@/shared/i18n';

// The OpenAPI document from src/http/handlers/api_docs.rs, shown without third-party scripts (the
// site's CSP allows none). Tools can read the same document at /api/openapi.json.
type Schema = {
    type?: string | string[];
    $ref?: string;
    items?: Schema;
    properties?: Record<string, Schema>;
    description?: string;
};
type Operation = {
    summary: string;
    description?: string;
    'x-ability'?: string;
    security?: unknown[];
    responses: Record<string, { description: string; content?: { 'application/json': { schema: Schema } } }>;
};
type Spec = {
    info: { title: string; description: string };
    servers: { url: string }[];
    paths: Record<string, Record<string, Operation>>;
    components: { schemas: Record<string, Schema> };
};

const props = defineProps<{ spec: Spec }>();
const { t } = useI18n();

const server = computed(() => props.spec.servers[0]?.url ?? '/api');

const endpoints = computed(() =>
    Object.entries(props.spec.paths).flatMap(([path, methods]) =>
        Object.entries(methods).map(([method, operation]) => ({ path, method: method.toUpperCase(), operation })),
    ),
);

function resolve(schema: Schema | undefined): { name: string; schema: Schema; list: boolean } | null {
    if (!schema) return null;
    if (schema.type === 'array' && schema.items) {
        const item = resolve(schema.items);
        return item ? { ...item, list: true } : null;
    }
    if (schema.$ref) {
        const name = schema.$ref.split('/').pop() ?? '';
        return { name, schema: props.spec.components.schemas[name] ?? {}, list: false };
    }
    return { name: '', schema, list: false };
}

function typeOf(schema: Schema): string {
    return Array.isArray(schema.type) ? schema.type.join(' | ') : (schema.type ?? 'object');
}

function curl(path: string, operation: Operation): string {
    const auth = operation.security?.length === 0 ? '' : ' \\\n  -H "Authorization: Bearer cms_…"';
    return `curl ${server.value}${path}${auth}`;
}
</script>

<template>
    <SiteLayout :title="t('API')" :description="spec.info.description">
        <h1 class="mb-2 text-3xl font-semibold tracking-tight">{{ spec.info.title }}</h1>
        <p class="mb-2 max-w-2xl text-muted-foreground">{{ spec.info.description }}</p>
        <p class="mb-10 text-sm">
            <a href="/api/openapi.json" class="underline underline-offset-4">openapi.json</a>
            ·
            <Link prefetch href="/settings/api-tokens" class="underline underline-offset-4">{{
                t('Create a token')
            }}</Link>
        </p>

        <div class="max-w-3xl space-y-6">
            <Card v-for="endpoint in endpoints" :key="endpoint.method + endpoint.path">
                <CardHeader>
                    <CardTitle class="flex flex-wrap items-center gap-2 font-mono text-base">
                        <Badge>{{ endpoint.method }}</Badge>
                        /api{{ endpoint.path }}
                        <Badge v-if="endpoint.operation['x-ability']" variant="secondary">
                            {{ endpoint.operation['x-ability'] }}
                        </Badge>
                        <Badge v-else-if="endpoint.operation.security?.length === 0" variant="outline">
                            {{ t('No token needed') }}
                        </Badge>
                    </CardTitle>
                    <CardDescription>
                        {{ endpoint.operation.summary
                        }}<template v-if="endpoint.operation.description">
                            — {{ endpoint.operation.description }}</template
                        >
                    </CardDescription>
                </CardHeader>
                <CardContent class="space-y-4 text-sm">
                    <pre
                        class="overflow-x-auto rounded-md bg-muted p-3 text-xs"
                    ><code>{{ curl(endpoint.path, endpoint.operation) }}</code></pre>

                    <template v-for="(response, status) in endpoint.operation.responses" :key="status">
                        <div v-if="status === '200'">
                            <p class="mb-2 font-medium">
                                200 · {{ response.description }}
                                <template v-if="resolve(response.content?.['application/json'].schema)?.list">
                                    ({{ t('a list') }})</template
                                >
                            </p>
                            <table class="w-full text-left text-xs">
                                <tbody>
                                    <tr
                                        v-for="(field, name) in resolve(response.content?.['application/json'].schema)
                                            ?.schema.properties ?? {}"
                                        :key="name"
                                        class="border-t"
                                    >
                                        <td class="py-1.5 pr-4 font-mono">{{ name }}</td>
                                        <td class="py-1.5 pr-4 text-muted-foreground">{{ typeOf(field) }}</td>
                                        <td class="py-1.5 text-muted-foreground">{{ field.description }}</td>
                                    </tr>
                                </tbody>
                            </table>
                        </div>
                        <p v-else class="text-muted-foreground">{{ status }} · {{ response.description }}</p>
                    </template>
                </CardContent>
            </Card>
        </div>
    </SiteLayout>
</template>
