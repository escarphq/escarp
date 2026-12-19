<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Guide } from '../../session/studio-session.svelte.ts';
	import type { CanvasEditor } from '../canvas-editor.svelte.ts';
	import { GUIDE_ATTRIBUTE, listRestingGuides, type GuideDraft } from './guides.ts';

	interface Props {
		editor: CanvasEditor;
		guides: readonly Guide[];
		draft: GuideDraft | undefined;
		interactive: boolean;
	}

	let { editor, guides, draft, interactive }: Props = $props();

	const visibleGuides = $derived(listRestingGuides(guides, draft));

	function offsetOf(axis: Guide['axis'], position: number): number {
		const screen = editor.toScreen({ x: position, y: position });
		return Math.round(axis === 'x' ? screen.x : screen.y);
	}
</script>

<div class="guides" aria-hidden="true">
	{#each visibleGuides as guide (guide.id)}
		<div
			class={['guide', guide.axis === 'x' ? 'vertical' : 'horizontal', { interactive }]}
			style:--offset="{offsetOf(guide.axis, guide.position)}px"
			{...{ [GUIDE_ATTRIBUTE]: guide.id }}
		></div>
	{/each}
	{#if draft}
		{@const offset = offsetOf(draft.axis, draft.position)}
		<div
			class={[
				'guide',
				draft.axis === 'x' ? 'vertical' : 'horizontal',
				{ discarding: draft.discarding }
			]}
			style:--offset="{offset}px"
		></div>
		{#if !draft.discarding}
			<span
				class={['position', draft.axis === 'x' ? 'vertical' : 'horizontal']}
				style:--offset="{offset}px"
			>
				{draft.axis.toUpperCase()}
				{draft.position}
			</span>
		{/if}
	{/if}
</div>

<style>
	.guides {
		position: absolute;
		inset: 0;
		z-index: var(--studio-layer-overlay);
		overflow: hidden;
		pointer-events: none;
	}

	.guide {
		--hit: 7px;
		position: absolute;
	}

	.guide::after {
		position: absolute;
		background-color: var(--studio-guide);
		content: '';
	}

	.guide.vertical {
		inset-block: 0;
		inset-inline-start: calc(var(--offset) - (var(--hit) - 1px) / 2);
		inline-size: var(--hit);
		cursor: ew-resize;
	}

	.guide.vertical::after {
		inset-block: 0;
		inset-inline-start: calc((var(--hit) - 1px) / 2);
		inline-size: 1px;
	}

	.guide.horizontal {
		inset-inline: 0;
		inset-block-start: calc(var(--offset) - (var(--hit) - 1px) / 2);
		block-size: var(--hit);
		cursor: ns-resize;
	}

	.guide.horizontal::after {
		inset-inline: 0;
		inset-block-start: calc((var(--hit) - 1px) / 2);
		block-size: 1px;
	}

	.interactive {
		pointer-events: auto;
	}

	.discarding::after {
		opacity: 0.35;
	}

	.position {
		position: absolute;
		padding: 0.0625rem var(--studio-gap-3);
		border-radius: var(--studio-radius);
		background-color: var(--studio-panel);
		box-shadow: 0 0 0 1px var(--studio-guide);
		color: var(--studio-text);
		font-size: var(--studio-font-size-xs);
		line-height: 1.4;
		white-space: nowrap;
	}

	.position.vertical {
		inset-block-start: var(--studio-gap-4);
		inset-inline-start: calc(var(--offset) + var(--studio-gap-3));
	}

	.position.horizontal {
		inset-block-start: calc(var(--offset) + var(--studio-gap-3));
		inset-inline-start: var(--studio-gap-4);
	}
</style>
