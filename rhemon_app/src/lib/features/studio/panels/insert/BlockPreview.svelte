<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { PREVIEW_VIEW_BOX, type PreviewMark } from './previews.ts';

	interface Props {
		marks: readonly PreviewMark[];
	}

	let { marks }: Props = $props();
</script>

<svg
	class="block-preview"
	viewBox="{PREVIEW_VIEW_BOX.x} {PREVIEW_VIEW_BOX.y} {PREVIEW_VIEW_BOX.width} {PREVIEW_VIEW_BOX.height}"
	preserveAspectRatio="xMidYMid meet"
	aria-hidden="true"
	focusable="false"
>
	{#each marks as mark, index (index)}
		{@const className = ['mark', `tone-${mark.tone}`, { dashed: mark.dashed }]}
		{#if mark.kind === 'rect'}
			<rect
				class={className}
				x={mark.x}
				y={mark.y}
				width={mark.width}
				height={mark.height}
				rx={mark.radius}
			/>
		{:else if mark.kind === 'circle'}
			<circle class={className} cx={mark.x} cy={mark.y} r={mark.radius} />
		{:else if mark.kind === 'line'}
			<line class={className} x1={mark.x1} y1={mark.y1} x2={mark.x2} y2={mark.y2} />
		{:else}
			<path class={className} d={mark.d} />
		{/if}
	{/each}
</svg>

<style>
	.block-preview {
		--preview-shade: 0.14;
		--preview-ink: 0.5;
		--preview-ink-strong: 0.8;
		--preview-line: 0.4;
		--preview-line-strong: 0.75;

		display: block;
		inline-size: 100%;
		block-size: 100%;
	}

	.mark {
		fill: none;
		stroke: none;
		stroke-linecap: round;
		stroke-linejoin: round;
		vector-effect: non-scaling-stroke;
	}

	.tone-shade {
		fill: currentColor;
		fill-opacity: var(--preview-shade);
	}

	.tone-ink {
		fill: currentColor;
		fill-opacity: var(--preview-ink);
	}

	.tone-ink-strong {
		fill: currentColor;
		fill-opacity: var(--preview-ink-strong);
	}

	.tone-line,
	.tone-line-strong {
		stroke: currentColor;
		stroke-width: 1;
		stroke-opacity: var(--preview-line);
	}

	.tone-line-strong {
		stroke-opacity: var(--preview-line-strong);
	}

	.dashed {
		stroke-dasharray: var(--studio-dash);
	}
</style>
