<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { findPattern, referPaint } from './series-style.ts';

	interface Props {
		scope: string;
		indexes: readonly number[];
		scale?: number;
	}

	let { scope, indexes, scale = 1 }: Props = $props();

	const SIZE = 8;
	const ANGLES = { rising: 45, falling: -45 } as const;

	const patterns = $derived(
		indexes.flatMap((index) => {
			const kind = findPattern(index);
			return kind ? [{ index, angle: ANGLES[kind] }] : [];
		})
	);
</script>

<defs>
	{#each patterns as { index, angle } (index)}
		<pattern
			id="{scope}-pattern-{index}"
			width={SIZE}
			height={SIZE}
			patternUnits="userSpaceOnUse"
			patternTransform="rotate({angle}) scale({scale})"
		>
			<rect width={SIZE} height={SIZE} style:fill={referPaint(index)} />
			<rect class="hatch" width={SIZE / 4} height={SIZE} />
		</pattern>
	{/each}
</defs>

<style>
	.hatch {
		fill: var(--chart-surface);
		fill-opacity: 0.45;
	}
</style>
