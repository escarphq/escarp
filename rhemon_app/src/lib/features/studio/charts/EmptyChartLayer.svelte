<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Table2 from '@lucide/svelte/icons/table-2';
	import { boxCenter } from '../canvas/geometry.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { hasChartNumbers, readChartData } from './chart-data.ts';

	const session = getStudioSession();
	const { editor, interaction } = session;

	const MIN_HEIGHT = 140;
	const BUTTON_POSITION = 0.78;

	const empty = $derived(
		[...editor.boxes].flatMap(([id, box]) => {
			const node = editor.document.nodes[id];
			const height = box.height * editor.screenScale;
			if (node?.type !== 'chart' || height < MIN_HEIGHT || box.rotation !== 0) return [];
			if (hasChartNumbers(readChartData(node))) return [];
			const y = box.y + box.height * BUTTON_POSITION;
			return [{ id, point: editor.toScreen({ x: boxCenter(box).x, y }) }];
		})
	);
</script>

{#if !interaction.gesturing}
	{#each empty as { id, point } (id)}
		<div
			class="empty-chart"
			role="presentation"
			style:left="{Math.round(point.x)}px"
			style:top="{Math.round(point.y)}px"
			onpointerdown={(event) => event.stopPropagation()}
			ondblclick={(event) => event.stopPropagation()}
		>
			<ActionButton primary onclick={() => session.openChartData(id)}>
				<Table2 class="studio-icon" aria-hidden="true" />
				{m.studio_chart_add_data()}
			</ActionButton>
		</div>
	{/each}
{/if}

<style>
	.empty-chart {
		position: absolute;
		z-index: var(--studio-layer-overlay);
		inline-size: max-content;
		translate: -50% -50%;
	}

	.empty-chart :global(.studio-icon) {
		display: inline-block;
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
		margin-inline-end: var(--studio-gap-2);
		vertical-align: text-bottom;
	}
</style>
