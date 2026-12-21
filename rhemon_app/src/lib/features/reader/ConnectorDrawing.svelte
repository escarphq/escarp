<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { ConnectorGeometry } from '#lib/features/documents/connector-geometry.ts';
	import type { ResolvedConnectorStroke } from '#lib/features/documents/connectors.ts';
	import { formatDashes, splitStrokeColor } from './connector-style.ts';

	interface Props {
		geometry: ConnectorGeometry;
		stroke: ResolvedConnectorStroke;
	}

	let { geometry, stroke }: Props = $props();

	const paint = $derived(splitStrokeColor(stroke.color));
</script>

<g fill="none" stroke={paint.color} stroke-width={stroke.width} opacity={paint.opacity}>
	<path
		d={geometry.line}
		stroke-dasharray={formatDashes(stroke.line, stroke.width)}
		stroke-linecap={stroke.line === 'dotted' ? 'round' : undefined}
	/>
	{#each geometry.markers as marker, index (index)}
		<path
			d={marker.data}
			fill={marker.filled ? paint.color : undefined}
			stroke={marker.filled ? 'none' : undefined}
		/>
	{/each}
</g>
