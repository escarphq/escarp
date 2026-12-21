<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import type { CropHandle } from '#lib/features/documents/image-crop.ts';
	import type { Point } from '../canvas/geometry.ts';
	import { RESIZE_HANDLES, resizeCursor } from '../canvas/resize.ts';
	import CropToolbar from './CropToolbar.svelte';
	import type { ImageCropEditor } from './image-crop-editor.svelte.ts';

	interface Props {
		crop: ImageCropEditor;
		host: HTMLElement;
	}

	const HANDLE_SIZE = 10;
	const PRIMARY_BUTTON = 0;

	let { crop, host }: Props = $props();

	const descriptionId = $props.id();

	let root: HTMLDivElement | undefined = $state();

	const geometry = $derived.by(() => {
		const { center, image, window, media, frame } = crop;
		return center && image && window && media && frame
			? { center, image, window, rotation: frame.rotation, source: media.src }
			: undefined;
	});

	$effect(() => {
		root?.focus({ preventScroll: true });
	});

	$effect(() => {
		if (crop.active && !crop.node) crop.finish(false);
	});

	function readPoint(event: PointerEvent): Point {
		const bounds = host.getBoundingClientRect();
		return { x: event.clientX - bounds.left, y: event.clientY - bounds.top };
	}

	function capture(event: PointerEvent): boolean {
		if (event.button !== PRIMARY_BUTTON || !(event.currentTarget instanceof Element)) return false;
		event.preventDefault();
		event.currentTarget.setPointerCapture(event.pointerId);
		return true;
	}

	function startMove(event: PointerEvent) {
		if (capture(event)) crop.startMove(readPoint(event));
	}

	function startResize(event: PointerEvent, handle: CropHandle) {
		if (capture(event)) crop.startResize(handle, readPoint(event));
	}

	function release(event: PointerEvent) {
		if (event.currentTarget instanceof Element) {
			event.currentTarget.releasePointerCapture(event.pointerId);
		}
		crop.endDrag();
	}

	function moveDrag(event: PointerEvent) {
		const target = event.currentTarget;
		if (target instanceof Element && target.hasPointerCapture(event.pointerId)) {
			crop.drag(readPoint(event), event.shiftKey);
		}
	}

	function handleKeydown(event: KeyboardEvent) {
		const onRoot = event.target === event.currentTarget;
		if ((onRoot || event.key === 'Escape') && crop.handleKey(event)) event.preventDefault();
		if (event.key !== 'Tab') event.stopPropagation();
	}

	function handleFocusOut(event: FocusEvent) {
		const next = event.relatedTarget;
		if (next instanceof Node && !root?.contains(next)) crop.finish(true);
	}
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
	bind:this={root}
	class="crop-layer"
	role="application"
	tabindex="-1"
	aria-label={m.studio_crop_label()}
	aria-describedby={descriptionId}
	onkeydown={handleKeydown}
	onfocusout={handleFocusOut}
	onpointerdown={(event) => event.stopPropagation()}
	ondblclick={(event) => event.stopPropagation()}
>
	<p id={descriptionId} class="visually-hidden">{m.studio_crop_description()}</p>
	{#if geometry}
		{@const { center, image, window, rotation, source } = geometry}
		<div
			class="local"
			style:transform="translate({center.x}px, {center.y}px) rotate({rotation}deg)"
		>
			<img
				class="original"
				src={source}
				alt=""
				draggable="false"
				style:left="{image.x}px"
				style:top="{image.y}px"
				style:width="{image.width}px"
				style:height="{image.height}px"
			/>
			<div
				class="shade"
				style:left="{image.x}px"
				style:top="{image.y}px"
				style:width="{image.width}px"
				style:height="{image.height}px"
			></div>
			<div
				class="window"
				role="presentation"
				style:left="{window.x}px"
				style:top="{window.y}px"
				style:width="{window.width}px"
				style:height="{window.height}px"
				onpointerdown={startMove}
				onpointermove={moveDrag}
				onpointerup={release}
				onpointercancel={release}
			>
				<img
					src={source}
					alt=""
					draggable="false"
					style:left="{image.x - window.x}px"
					style:top="{image.y - window.y}px"
					style:width="{image.width}px"
					style:height="{image.height}px"
				/>
				<span class="thirds" aria-hidden="true"></span>
			</div>
			{#each RESIZE_HANDLES as handle (handle.id)}
				<span
					class="handle"
					role="presentation"
					style:left="{window.x + ((handle.x + 1) / 2) * window.width - HANDLE_SIZE / 2}px"
					style:top="{window.y + ((handle.y + 1) / 2) * window.height - HANDLE_SIZE / 2}px"
					style:width="{HANDLE_SIZE}px"
					style:height="{HANDLE_SIZE}px"
					style:cursor={resizeCursor(handle, rotation)}
					onpointerdown={(event) => startResize(event, handle)}
					onpointermove={moveDrag}
					onpointerup={release}
					onpointercancel={release}
				></span>
			{/each}
		</div>
	{/if}
	<CropToolbar {crop} onapply={() => crop.finish(true)} oncancel={() => crop.finish(false)} />
</div>

<style>
	.crop-layer {
		position: absolute;
		inset: 0;
		z-index: var(--studio-layer-overlay);
		overflow: hidden;
		outline: none;
		pointer-events: none;
	}

	.local {
		position: absolute;
		inset-block-start: 0;
		inset-inline-start: 0;
		inline-size: 0;
		block-size: 0;
	}

	.original,
	.shade,
	.window,
	.window img,
	.handle {
		position: absolute;
	}

	.original,
	.window img {
		max-inline-size: none;
		user-select: none;
		-webkit-user-drag: none;
	}

	.shade {
		background-color: oklch(0% 0 0 / 0.6);
	}

	.window {
		--thirds-line: oklch(100% 0 0 / 0.7);

		overflow: hidden;
		box-shadow: 0 0 0 1px var(--studio-accent);
		cursor: move;
		pointer-events: auto;
		touch-action: none;
	}

	.thirds {
		position: absolute;
		inset: 0;
		background:
			linear-gradient(var(--thirds-line), var(--thirds-line)) 33.333% 0 / 1px 100% no-repeat,
			linear-gradient(var(--thirds-line), var(--thirds-line)) 66.666% 0 / 1px 100% no-repeat,
			linear-gradient(var(--thirds-line), var(--thirds-line)) 0 33.333% / 100% 1px no-repeat,
			linear-gradient(var(--thirds-line), var(--thirds-line)) 0 66.666% / 100% 1px no-repeat;
		pointer-events: none;
	}

	.handle {
		border: 1px solid var(--studio-accent);
		border-radius: 1px;
		background-color: #ffffff;
		pointer-events: auto;
		touch-action: none;
	}
</style>
