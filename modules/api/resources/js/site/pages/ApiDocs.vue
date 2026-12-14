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
    allOf?: Schema[];
    items?: Schema;
    properties?: Record<string, Schema>;
    required?: string[];
    description?: string;
    format?: string;
};
type Parameter = { name: string; in: string; required?: boolean; description?: string; schema?: Schema };
type Operation = {
    summary: string;
    description?: string;
    'x-scope'?: string;
    security?: unknown[];
    parameters?: Parameter[];
    requestBody?: { content: Record<string, { schema: Schema }> };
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
    if (schema.allOf?.length) return resolve(schema.allOf[0]);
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

function curl(method: string, path: string, operation: Operation): string {
    const lines = [method === 'GET' ? `curl ${server.value}${path}` : `curl -X ${method} ${server.value}${path}`];
    if (operation.security?.length !== 0) lines.push('-H "Authorization: Bearer cms_…"');
    if (operation.parameters?.some((parameter) => parameter.in === 'header' && parameter.name === 'If-Match')) {
        lines.push(`-H 'If-Match: "…"'`);
    }
    const sent = body(operation);
    if (sent?.form) {
        for (const [name, field] of Object.entries(sent.schema.properties ?? {})) {
            lines.push(field.format === 'binary' ? `-F "${name}=@…"` : `-F "${name}=…"`);
        }
    } else if (sent) {
        lines.push('-H "Content-Type: application/json" -d \'{…}\'');
    }
    return lines.join(' \\\n  ');
}

// A JSON body, or a multipart form for uploads.
function body(operation: Operation): { schema: Schema; form: boolean } | null {
    const content = operation.requestBody?.content;
    const form = content?.['multipart/form-data'];
    const schema = resolve((form ?? content?.['application/json'])?.schema)?.schema;
    return schema ? { schema, form: Boolean(form) } : null;
}

const succeeded = (status: string | number) => String(status).startsWith('2');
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
                        <Badge v-if="endpoint.operation['x-scope']" variant="secondary">
                            {{ endpoint.operation['x-scope'] }}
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
                    ><code>{{ curl(endpoint.method, endpoint.path, endpoint.operation) }}</code></pre>

                    <div v-if="endpoint.operation.parameters?.length">
                        <p class="mb-2 font-medium">{{ t('Parameters') }}</p>
                        <table class="w-full text-left text-xs">
                            <tbody>
                                <tr
                                    v-for="parameter in endpoint.operation.parameters"
                                    :key="parameter.in + parameter.name"
                                    class="border-t"
                                >
                                    <td class="py-1.5 pr-4 font-mono">{{ parameter.name }}</td>
                                    <td class="py-1.5 pr-4 text-muted-foreground">
                                        {{ parameter.in
                                        }}<template v-if="parameter.required">, {{ t('required') }}</template>
                                    </td>
                                    <td class="py-1.5 text-muted-foreground">{{ parameter.description }}</td>
                                </tr>
                            </tbody>
                        </table>
                    </div>

                    <div v-if="body(endpoint.operation)">
                        <p class="mb-2 font-medium">
                            {{ body(endpoint.operation)?.form ? t('Body (form)') : t('Body (JSON)') }}
                        </p>
                        <table class="w-full text-left text-xs">
                            <tbody>
                                <tr
                                    v-for="(field, name) in body(endpoint.operation)?.schema.properties ?? {}"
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

                    <template v-for="(response, status) in endpoint.operation.responses" :key="status">
                        <div v-if="succeeded(status)">
                            <p class="mb-2 font-medium">
                                {{ status }} · {{ response.description }}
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
