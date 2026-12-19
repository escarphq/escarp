<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { NodeId } from '#lib/features/documents/types.ts';
	import type { RenderContext } from './context.ts';
	import NodeRenderer from './NodeRenderer.svelte';

	interface Props {
		id: NodeId;
		context: RenderContext;
	}

	let { id, context }: Props = $props();

	const childIds = $derived(context.tree.children.get(id) ?? []);
</script>

{#each childIds as childId (childId)}
	<NodeRenderer id={childId} {context} />
{/each}
