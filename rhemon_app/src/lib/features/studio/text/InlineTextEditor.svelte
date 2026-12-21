<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import type { TextEditRequest } from '../canvas/canvas-editor.svelte.ts';
	import { NODE_ID_ATTRIBUTE } from '../canvas/measure.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import FormatBar from './FormatBar.svelte';
	import { finishWhenFocusLeaves, openTextEditor, TEXT_EDITOR_CLASS } from './session-editor.ts';
	import type { TextEditor } from './text-editor.svelte.ts';

	interface Props {
		request: TextEditRequest;
		host: HTMLElement;
	}

	const BAR_GAP = 8;
	const BAR_HEIGHT = 34;

	let { request, host }: Props = $props();

	const session = getStudioSession();
	const { editor } = session;

	let textEditor = $state.raw<TextEditor | undefined>();
	let barElement: HTMLElement | undefined = $state();

	const box = $derived(editor.boxes.get(request.id));
	const position = $derived.by(() => {
		if (!box) return undefined;
		const top = editor.toScreen({ x: box.x, y: box.y });
		const above = top.y - BAR_HEIGHT - BAR_GAP;
		const bottom = editor.toScreen({ x: box.x, y: box.y + box.height });
		return {
			x: Math.round(Math.max(top.x, BAR_GAP)),
			y: Math.round(above >= BAR_GAP ? above : bottom.y + BAR_GAP)
		};
	});

	const handleFocusOut = finishWhenFocusLeaves(
		session,
		(target) =>
			(barElement?.contains(target) ?? false) || (textEditor?.view.dom.contains(target) ?? false)
	);

	onMount(() => {
		const frame = host.querySelector<HTMLElement>(
			`[${NODE_ID_ATTRIBUTE}="${CSS.escape(request.id)}"]`
		);
		const original = frame?.firstElementChild;
		if (!(original instanceof HTMLElement)) {
			session.finishTextEdit();
			return;
		}
		const mount = document.createElement(original.tagName);
		mount.className = `${original.className} ${TEXT_EDITOR_CLASS}`;
		original.after(mount);
		original.style.display = 'none';
		const created = openTextEditor(session, request, mount, () => session.focusCanvas(), {
			onEditCitation: () => session.sources.openCitation()
		});
		textEditor = created;
		mount.addEventListener('focusout', handleFocusOut);
		if (!created) session.finishTextEdit();
		return () => {
			mount.removeEventListener('focusout', handleFocusOut);
			created?.destroy();
			mount.remove();
			original.style.removeProperty('display');
		};
	});
</script>

{#if textEditor && position}
	<div class="format-bar-position" style:left="{position.x}px" style:top="{position.y}px">
		<FormatBar
			bind:element={barElement}
			{textEditor}
			apple={session.apple}
			onfocusout={handleFocusOut}
		/>
	</div>
{/if}

<style>
	.format-bar-position {
		position: absolute;
		z-index: var(--studio-layer-chrome);
	}

	:global(.studio-text-editor) {
		outline: none;
		cursor: text;
		pointer-events: auto;
		user-select: text;
		white-space: pre-wrap;
		overflow-wrap: break-word;
		caret-color: var(--studio-accent);
		box-shadow: 0 0 0 1px var(--studio-accent);
	}

	:global(.studio-text-editor .studio-list) {
		display: grid;
		gap: var(--space-1);
		padding-inline-start: var(--space-5);
	}

	:global(.studio-text-editor .studio-quote) {
		display: grid;
		gap: var(--space-2);
		margin: 0;
		padding-inline-start: var(--space-4);
		border-inline-start: 3px solid var(--color-border);
	}

	:global(.studio-text-editor .studio-quote > blockquote) {
		margin: 0;
	}

	:global(.studio-text-editor .studio-quote > figcaption) {
		color: var(--color-text-muted);
		font-size: 0.875em;
	}

	:global(
		.studio-text-editor
			.studio-quote
			> figcaption:has(> br.ProseMirror-trailingBreak:only-child)::before
	) {
		content: attr(data-placeholder);
		float: inline-start;
		block-size: 0;
		color: var(--color-text-muted);
		pointer-events: none;
	}

	:global(.studio-text-editor .studio-citation) {
		color: var(--color-text-muted);
		cursor: default;
	}

	:global(.studio-text-editor .studio-math) {
		cursor: pointer;
	}

	:global(.studio-text-editor .studio-redaction),
	:global(.studio-text-editor .studio-opaque-inline),
	:global(.studio-text-editor .studio-opaque-block) {
		border: 1px dashed var(--studio-border-strong);
		border-radius: var(--studio-radius);
		color: var(--color-text-muted);
		cursor: default;
	}

	:global(.studio-text-editor .studio-redaction),
	:global(.studio-text-editor .studio-opaque-inline) {
		padding-inline: var(--space-1);
	}

	:global(.studio-text-editor .studio-opaque-block) {
		padding: var(--space-2) var(--space-3);
		font-size: var(--font-size-sm);
	}

	:global(.studio-text-editor .ProseMirror-selectednode) {
		outline: 2px solid var(--studio-accent);
	}
</style>
