<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { isKnownNode } from '#lib/features/documents/tree.ts';
	import type { NodeId } from '#lib/features/documents/types.ts';
	import type { RenderContext } from './context.ts';
	import NodeChildren from './NodeChildren.svelte';
	import { resolveNodeComponent } from './registry.ts';

	interface Props {
		id: NodeId;
		context: RenderContext;
	}

	let { id, context }: Props = $props();

	const node = $derived(context.document.nodes[id]);
</script>

{#if isKnownNode(node)}
	{@const NodeComponent = resolveNodeComponent(node)}
	<NodeComponent {id} {node} {context} />
{:else}
	<NodeChildren {id} {context} />
{/if}
