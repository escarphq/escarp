<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ArticleDocument from '#lib/features/reader/ArticleDocument.svelte';
	import type { MediaResolver } from '#lib/features/reader/media.ts';
	import type { CanvasEditor } from './canvas-editor.svelte.ts';
	import { measureStage } from './measure.ts';

	interface Props {
		editor: CanvasEditor;
		resolveMedia: MediaResolver;
	}

	let { editor, resolveMedia }: Props = $props();

	let stage: HTMLDivElement | undefined = $state();

	const transform = $derived(
		`translate(${editor.viewport.x}px, ${editor.viewport.y}px) scale(${editor.viewport.zoom})`
	);

	function measure() {
		if (stage) editor.measurement = measureStage(stage, editor.designScale);
	}

	$effect(() => {
		if (editor.document && stage) editor.measurement = measureStage(stage, editor.designScale);
	});

	$effect(() => {
		if (!stage) return;
		const observer = new ResizeObserver(measure);
		observer.observe(stage);
		document.fonts.ready.then(measure, measure);
		return () => observer.disconnect();
	});
</script>

<div
	bind:this={stage}
	class={['stage', { interactive: editor.readerPreview }]}
	style:inline-size="{editor.stageWidth}px"
	style:transform
	onloadcapture={measure}
>
	<ArticleDocument document={editor.document} {resolveMedia} />
</div>

<style>
	.stage {
		position: absolute;
		top: 0;
		left: 0;
		transform-origin: 0 0;
		background-color: var(--color-background);
		box-shadow: var(--shadow-md);
		pointer-events: none;
		user-select: none;
	}

	.interactive {
		pointer-events: auto;
		user-select: auto;
	}
</style>
