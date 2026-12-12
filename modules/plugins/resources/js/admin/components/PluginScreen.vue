<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import type { PluginScreen } from '@/shared/types';
import PluginScreenButton from './PluginScreenButton.vue';
import PluginScreenForm from './PluginScreenForm.vue';

// Draws a screen or card a plugin's code described as JSON (modules/plugins/src/screen.rs), with
// the admin's own components: everything it sent is shown as text.
defineProps<{ screen: PluginScreen; base: string }>();
</script>

<template>
    <div class="space-y-6">
        <template v-for="(section, index) in screen.sections" :key="index">
            <p v-if="section.type === 'text'" class="max-w-prose whitespace-pre-line text-sm text-default">
                {{ section.text }}
            </p>
            <div v-else-if="section.type === 'stats'" class="grid gap-4 sm:grid-cols-4">
                <div v-for="item in section.items" :key="item.label">
                    <p class="text-sm text-muted">{{ item.label }}</p>
                    <p class="text-2xl font-semibold text-highlighted">{{ item.value }}</p>
                </div>
            </div>
            <template v-else-if="section.type === 'table'">
                <p v-if="!section.rows.length" class="text-sm text-muted">{{ section.empty }}</p>
                <div v-else class="overflow-x-auto">
                    <table class="w-full text-left text-sm">
                        <thead class="border-b border-default text-muted">
                            <tr>
                                <th v-for="column in section.columns" :key="column" class="py-2 pr-4 font-medium">
                                    {{ column }}
                                </th>
                            </tr>
                        </thead>
                        <tbody class="divide-y divide-default">
                            <tr v-for="(row, rowIndex) in section.rows" :key="rowIndex">
                                <td v-for="(cell, cellIndex) in row" :key="cellIndex" class="py-2 pr-4">{{ cell }}</td>
                            </tr>
                        </tbody>
                    </table>
                </div>
            </template>
            <PluginScreenForm
                v-else-if="section.type === 'form'"
                :action="section.action"
                :submit="section.submit"
                :fields="section.fields"
                :base="base"
            />
            <div v-else-if="section.type === 'actions'" class="flex flex-wrap gap-2">
                <PluginScreenButton v-for="item in section.items" :key="item.action" :item="item" :base="base" />
            </div>
            <p v-else-if="section.type === 'link'" class="text-sm">
                <span v-if="section.text" class="me-1 text-muted">{{ section.text }}</span>
                <Link :href="section.href" class="font-medium text-primary hover:underline">{{ section.label }}</Link>
            </p>
        </template>
    </div>
</template>
