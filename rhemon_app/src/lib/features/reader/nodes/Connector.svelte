<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolveConnector, resolveConnectorLayer } from '#lib/features/documents/connectors.ts';
	import type { ConnectorNode } from '#lib/features/documents/types.ts';
	import { formatConnectorStyle, listConnectorDrawings } from '../connector-style.ts';
	import ConnectorDrawing from '../ConnectorDrawing.svelte';
	import type { NodeProps } from '../context.ts';

	let { id, node, context }: NodeProps<ConnectorNode> = $props();

	const stroke = $derived(resolveConnector(node)?.stroke);
	const layouts = $derived(context.connectors.get(id));
	const drawings = $derived(layouts ? listConnectorDrawings(layouts) : []);
	const alt = $derived(typeof node.alt === 'string' && node.alt !== '' ? node.alt : undefined);
</script>

{#if stroke && layouts}
	<div
		class={[
			'frame',
			'frame-connector',
			Object.keys(layouts).map((breakpoint) => `placed-${breakpoint}`)
		]}
		data-node-id={id}
		style={formatConnectorStyle(layouts, resolveConnectorLayer(node))}
		aria-hidden={alt === undefined ? 'true' : undefined}
	>
		{#each drawings as { geometry, breakpoints } (breakpoints[0])}
			{@const { x, y, width, height } = geometry.bounds}
			<svg
				class={breakpoints.map((breakpoint) => `drawn-${breakpoint}`)}
				viewBox="{x} {y} {width} {height}"
				role={alt === undefined ? undefined : 'img'}
				aria-label={alt}
			>
				<ConnectorDrawing {geometry} {stroke} />
			</svg>
		{/each}
	</div>
{/if}
{#if alt !== undefined}
	<p class="connector-description visually-hidden">{alt}</p>
{/if}
