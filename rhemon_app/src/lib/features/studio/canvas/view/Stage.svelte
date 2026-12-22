<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import '#lib/styles/encyclopedia.css';
	import ArticleDocument from '#lib/features/reader/ArticleDocument.svelte';
	import type { PublicProfile } from '#lib/features/profiles/api.ts';
	import ProfileView from '#lib/features/profiles/ProfileView.svelte';
	import type { MediaProblemResolver, MediaResolver } from '#lib/features/reader/media.ts';
	import type { StudioFormulas } from '../../formulas/studio-formulas.svelte.ts';
	import type { ArtboardTheme } from '../../session/studio-session.svelte.ts';
	import type { CanvasEditor } from '../canvas-editor.svelte.ts';
	import { measureStage, NODE_ID_ATTRIBUTE } from '../measure.ts';

	interface Props {
		editor: CanvasEditor;
		resolveMedia: MediaResolver;
		describeMediaProblem: MediaProblemResolver;
		formulas: StudioFormulas;
		theme: ArtboardTheme;
		language: string | undefined;
		profile: PublicProfile | undefined;
	}

	let { editor, resolveMedia, describeMediaProblem, formulas, theme, language, profile }: Props =
		$props();

	let stage: HTMLDivElement | undefined = $state();

	const transform = $derived(
		`translate(${editor.viewport.x}px, ${editor.viewport.y}px) scale(${editor.viewport.zoom})`
	);

	function measure() {
		if (stage) editor.measurement = measureStage(stage, editor.designScale);
	}

	$effect(() => {
		if (editor.document && formulas.examined && stage) {
			editor.measurement = measureStage(stage, editor.designScale);
		}
	});

	$effect(() => {
		const id = editor.textEdit?.id;
		const frame =
			id === undefined
				? undefined
				: stage?.querySelector(`[${NODE_ID_ATTRIBUTE}="${CSS.escape(id)}"]`);
		if (!frame) return;
		const observer = new ResizeObserver(measure);
		observer.observe(frame);
		return () => observer.disconnect();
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
	data-theme={theme}
	style:inline-size="{editor.stageWidth}px"
	style:transform
	onloadcapture={measure}
>
	{#if editor.readerPreview && profile}
		<div class="profile-preview" data-area="encyclopedia">
			<ProfileView
				{profile}
				document={editor.document}
				{language}
				{resolveMedia}
				{describeMediaProblem}
				resolveFormula={formulas.resolve}
			/>
		</div>
	{:else}
		<ArticleDocument
			document={editor.document}
			{language}
			{resolveMedia}
			{describeMediaProblem}
			resolveFormula={formulas.resolve}
		/>
	{/if}
</div>

<style>
	.stage {
		--document-pointer-events: none;

		position: absolute;
		inset-block-start: 0;
		inset-inline-start: 0;
		z-index: var(--studio-layer-canvas);
		transform-origin: 0 0;
		box-shadow: var(--studio-shadow-artboard);
		font-family: var(--font-family-sans);
		font-size: var(--font-size-md);
		line-height: var(--line-height-normal);
		pointer-events: none;
		user-select: none;
	}

	.profile-preview {
		container: profile-preview / inline-size;
	}

	.interactive {
		--document-pointer-events: auto;

		pointer-events: auto;
		user-select: auto;
	}
</style>
