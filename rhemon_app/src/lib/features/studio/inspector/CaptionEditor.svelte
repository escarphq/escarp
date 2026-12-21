<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount, tick } from 'svelte';
	import type { TextEditRequest } from '../canvas/canvas-editor.svelte.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import FormatBar from '../text/FormatBar.svelte';
	import { finishWhenFocusLeaves, openTextEditor } from '../text/session-editor.ts';
	import type { TextEditor } from '../text/text-editor.svelte.ts';

	interface Props {
		request: TextEditRequest;
		lines?: number;
		returnFocus?: () => void;
	}

	let { request, lines = 2, returnFocus = () => void focusCaptionTrigger() }: Props = $props();

	const session = getStudioSession();

	let host: HTMLElement | undefined = $state();
	let mount: HTMLElement | undefined = $state();
	let textEditor = $state.raw<TextEditor | undefined>();

	async function focusCaptionTrigger() {
		await tick();
		document.querySelector<HTMLElement>('[data-caption-trigger]')?.focus();
	}

	const handleFocusOut = finishWhenFocusLeaves(
		session,
		(target) => host?.contains(target) ?? false
	);

	onMount(() => {
		if (!mount) return;
		const created = openTextEditor(session, request, mount, returnFocus, {
			onEditCitation: () => session.sources.openCitation()
		});
		textEditor = created;
		if (!created) session.finishTextEdit();
		return () => {
			if (session.editor.textEdit === request) session.finishTextEdit();
			created?.destroy();
		};
	});
</script>

<div class="caption-editor" bind:this={host}>
	{#if textEditor}
		<FormatBar {textEditor} apple={session.apple} onfocusout={handleFocusOut} />
	{/if}
	<div
		bind:this={mount}
		class="caption"
		style:--caption-lines={lines}
		onfocusout={handleFocusOut}
	></div>
</div>

<style>
	.caption-editor {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--studio-gap-3);
	}

	.caption {
		min-block-size: calc(var(--studio-field-height) * var(--caption-lines));
		padding: var(--studio-gap-3) var(--studio-gap-4);
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
		box-shadow: inset 0 0 0 1px var(--studio-accent);
		caret-color: var(--studio-accent);
		color: var(--studio-text);
		line-height: var(--line-height-snug);
		outline: none;
		overflow-wrap: anywhere;
		user-select: text;
		white-space: pre-wrap;
		cursor: text;
	}

	.caption :global(a) {
		color: var(--studio-accent-text);
	}
</style>
