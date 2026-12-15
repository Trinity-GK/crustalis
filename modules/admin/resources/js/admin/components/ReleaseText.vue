<script setup lang="ts">
import { h, type VNode } from 'vue';

// A line of a release's notes, which are Markdown: code, bold, italics and links, built as elements
// rather than HTML. Links into the repository (`docs/upgrading.md`) open at the release's tag.
const props = defineProps<{ text: string; docsUrl?: string }>();

const pattern = /`([^`]+)`|\*\*(.+?)\*\*|\[([^\]]+)\]\(([^)\s]+)\)|(?<![\w*])\*([^*\s][^*]*?)\*(?![\w*])/g;

function href(target: string): string | null {
    if (target.startsWith('https://')) return target;
    if (!props.docsUrl || /^[a-z][a-z0-9+.-]*:|^\/|^#/i.test(target)) return null;
    return props.docsUrl + target.replace(/^\.\//, '');
}

function render(text: string): (VNode | string)[] {
    const nodes: (VNode | string)[] = [];
    let last = 0;
    for (const match of text.matchAll(pattern)) {
        nodes.push(text.slice(last, match.index));
        last = match.index + match[0].length;
        const [, code, bold, label, target, italic] = match;
        if (code !== undefined) nodes.push(h('code', { class: 'rounded bg-elevated px-1 text-xs' }, code));
        else if (bold !== undefined) nodes.push(h('strong', render(bold)));
        else if (italic !== undefined) nodes.push(h('em', render(italic)));
        else {
            const to = href(target);
            nodes.push(
                to
                    ? h(
                          'a',
                          {
                              href: to,
                              target: '_blank',
                              rel: 'noopener noreferrer',
                              class: 'text-primary underline',
                          },
                          render(label),
                      )
                    : h('span', render(label)),
            );
        }
    }
    nodes.push(text.slice(last));
    return nodes.filter((node) => node !== '');
}

const Text = () => render(props.text);
</script>

<template>
    <span><Text /></span>
</template>
