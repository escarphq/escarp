<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { untrack } from 'svelte';
	import type { Breakpoint } from '#lib/features/documents/types.ts';
	import { BREAKPOINT_LABELS, getStudioSession } from '../../session/studio-session.svelte.ts';
	import SelectionOverlay from './SelectionOverlay.svelte';
	import Stage from './Stage.svelte';

	const session = getStudioSession();
	const { editor, interaction } = session;

	const DOT_SPACING = 16;
	const MIN_DOT_SPACING = 10;
	const ARTBOARD_LABEL_OFFSET = 20;

	const descriptionId = $props.id();

	let element: HTMLDivElement | undefined = $state();
	let fittedBreakpoint: Breakpoint | undefined;

	const dotSpacing = $derived.by(() => {
		let spacing = DOT_SPACING * editor.viewport.zoom;
		while (spacing < MIN_DOT_SPACING) spacing *= 2;
		return spacing;
	});

	const artboardLabel = $derived({
		position: editor.viewport.toScreen({ x: 0, y: 0 }),
		name: BREAKPOINT_LABELS[editor.breakpoint],
		detail: editor.layout
			? `${editor.stageWidth} px${editor.layoutMode === 'inherited' ? ' · scaled from Desktop' : ''}`
			: `${editor.stageWidth} px · Reading flow`
	});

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

	function openContextMenu(event: MouseEvent) {
		if (!element || editor.readerPreview) return;
		event.preventDefault();
		const rect = element.getBoundingClientRect();
		const targetId = interaction.hitTest({
			x: event.clientX - rect.left,
			y: event.clientY - rect.top
		});
		if (targetId !== undefined && !editor.selection.has(targetId)) {
			editor.selection.replace([targetId]);
		}
		session.openContextMenu({ x: event.clientX, y: event.clientY, targetId });
	}
</script>

<div
	bind:this={element}
	bind:clientWidth={editor.viewport.width}
	bind:clientHeight={editor.viewport.height}
	class={[
		'viewport',
		{
			dots: session.view.dotGrid,
			grab: interaction.spacePressed || session.tool === 'hand',
			panning: interaction.panning,
			placing: interaction.placer !== undefined
		}
	]}
	style:--dot-spacing="{dotSpacing}px"
	style:--dot-x="{editor.viewport.x}px"
	style:--dot-y="{editor.viewport.y}px"
	role="application"
	aria-label="Canvas"
	aria-describedby={descriptionId}
	onpointerdown={(event) => element && interaction.pointerDown(event, element)}
	onpointermove={(event) => element && interaction.pointerMove(event, element)}
	onpointerup={(event) => element && interaction.pointerUp(event, element)}
	onpointercancel={(event) => interaction.pointerCancel(event)}
	onpointerleave={() => interaction.pointerLeave()}
	oncontextmenu={openContextMenu}
>
	<p id={descriptionId} class="visually-hidden">
		Select elements with the pointer or in the layers panel. Arrow keys move the selection, and the
		inspector sets exact positions.
	</p>
	<span
		class="artboard-label"
		style:left="{artboardLabel.position.x}px"
		style:top="{artboardLabel.position.y - ARTBOARD_LABEL_OFFSET}px"
	>
		<strong>{artboardLabel.name}</strong>
		{artboardLabel.detail}
	</span>
	<Stage {editor} resolveMedia={session.resolveMedia} theme={session.view.artboardTheme} />
	{#if !editor.readerPreview}
		<SelectionOverlay {editor} {interaction} />
	{/if}
</div>

<style>
	.viewport {
		position: relative;
		inline-size: 100%;
		block-size: 100%;
		overflow: hidden;
		background-color: var(--studio-workspace);
		touch-action: none;
		cursor: default;
	}

	.dots {
		background-image: radial-gradient(
			circle at 1px 1px,
			var(--studio-workspace-dot) 1px,
			transparent 1.25px
		);
		background-position: var(--dot-x) var(--dot-y);
		background-size: var(--dot-spacing) var(--dot-spacing);
	}

	.grab {
		cursor: grab;
	}

	.panning {
		cursor: grabbing;
	}

	.placing {
		cursor: crosshair;
	}

	.artboard-label {
		position: absolute;
		display: flex;
		gap: var(--studio-gap-3);
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		white-space: nowrap;
		pointer-events: none;
	}

	.artboard-label strong {
		color: var(--studio-text-muted);
		font-weight: var(--font-weight-semibold);
	}
</style>
