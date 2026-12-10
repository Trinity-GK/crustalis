// `as-child` without a component library: renders the single child element with this component's
// attributes, classes and listeners merged onto it (so <Button as-child><Link /></Button> is a link
// that looks like a button).
import { Comment, Fragment, cloneVNode, defineComponent, type VNode } from 'vue';

function elements(nodes: VNode[]): VNode[] {
    return nodes.flatMap((node) => (node.type === Fragment ? elements(node.children as VNode[]) : [node]));
}

export const Slot = defineComponent({
    name: 'Slot',
    inheritAttrs: false,
    setup(_, { attrs, slots }) {
        return () => {
            const [child] = elements(slots.default?.() ?? []).filter((node) => node.type !== Comment);
            return child ? cloneVNode(child, attrs, true) : null;
        };
    },
});
