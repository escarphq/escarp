<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { ChartKind } from '#lib/features/documents/types.ts';
	import { findMarkerPath, referFill, referPaint } from './series-style.ts';

	interface Props {
		scope: string;
		index: number;
		kind: ChartKind;
	}

	let { scope, index, kind }: Props = $props();
</script>

<svg class="key" viewBox="0 0 16 12" aria-hidden="true" focusable="false">
	{#if kind === 'line'}
		<path class="line" d="M0 6H16" style:stroke={referPaint(index)} />
		<path d={findMarkerPath(index)} transform="translate(8 6)" style:fill={referPaint(index)} />
	{:else}
		<rect width="16" height="12" rx="2" style:fill={referFill(scope, index)} />
	{/if}
</svg>

<style>
	.key {
		flex: none;
		inline-size: 1.15em;
		block-size: 0.86em;
	}

	.line {
		stroke-width: 2;
	}
</style>
