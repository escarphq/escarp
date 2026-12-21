<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { ChartNode } from '#lib/features/documents/types.ts';
	import type { NodeProps } from '../context.ts';
	import Frame from '../Frame.svelte';

	let { id, node, context }: NodeProps<ChartNode> = $props();
</script>

<Frame {id} {node} {context} kind="block">
	<figure class="chart">
		<figcaption>{node.title}</figcaption>
	</figure>
</Frame>
