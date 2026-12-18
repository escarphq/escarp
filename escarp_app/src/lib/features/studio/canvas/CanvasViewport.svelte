<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { untrack } from 'svelte';
	import type { Breakpoint } from '#lib/features/documents/types.ts';
	import type { MediaResolver } from '#lib/features/reader/media.ts';
	import type { CanvasEditor } from './canvas-editor.svelte.ts';
	import CanvasOverlay from './CanvasOverlay.svelte';
	import CanvasStage from './CanvasStage.svelte';
	import type { CanvasInteraction } from './interaction.svelte.ts';

	interface Props {
		editor: CanvasEditor;
		interaction: CanvasInteraction;
		resolveMedia: MediaResolver;
	}

	let { editor, interaction, resolveMedia }: Props = $props();

	const descriptionId = $props.id();

	let element: HTMLDivElement | undefined = $state();
	let fittedBreakpoint: Breakpoint | undefined;

	$effect(() => {
		const breakpoint = editor.breakpoint;
		if (editor.viewport.width === 0 || breakpoint === fittedBreakpoint) return;
		fittedBreakpoint = breakpoint;
		untrack(() => editor.viewport.fitWidth(editor.stageWidth));
	});

	$effect(() => {
		const target = element;
		if (!target) return;
		const onWheel = (event: WheelEvent) => interaction.wheel(event, target);
		target.addEventListener('wheel', onWheel, { passive: false });
		return () => target.removeEventListener('wheel', onWheel);
	});
</script>

<div
	bind:this={element}
	bind:clientWidth={editor.viewport.width}
	bind:clientHeight={editor.viewport.height}
	class={['viewport', { grab: interaction.spacePressed, panning: interaction.panning }]}
	role="region"
	aria-label="Canvas"
	aria-describedby={descriptionId}
	onpointerdown={(event) => element && interaction.pointerDown(event, element)}
	onpointermove={(event) => element && interaction.pointerMove(event, element)}
	onpointerup={(event) => element && interaction.pointerUp(event, element)}
	onpointercancel={(event) => interaction.pointerCancel(event)}
	onpointerleave={() => interaction.pointerLeave()}
>
	<p id={descriptionId} class="visually-hidden">
		Select elements with the pointer or in the layers panel. Arrow keys move the selection, and the
		properties panel sets exact positions.
	</p>
	<CanvasStage {editor} {resolveMedia} />
	{#if !editor.readerPreview}
		<CanvasOverlay {editor} {interaction} />
	{/if}
</div>

<style>
	.viewport {
		position: relative;
		flex: 1;
		overflow: hidden;
		min-inline-size: 0;
		min-block-size: 0;
		background-color: var(--color-surface-muted);
		touch-action: none;
		cursor: default;
	}

	.grab {
		cursor: grab;
	}

	.panning {
		cursor: grabbing;
	}
</style>
