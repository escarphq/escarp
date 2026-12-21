<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { hasInlineContent, toPlainText } from '#lib/features/documents/content.ts';
	import type { DocumentNode, NodeId } from '#lib/features/documents/types.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import PanelSection from '../ui/PanelSection.svelte';
	import CaptionEditor from './CaptionEditor.svelte';

	interface Props {
		id: NodeId;
		node: DocumentNode;
		note?: string;
	}

	let { id, node, note }: Props = $props();

	const session = getStudioSession();
	const { editor } = session;

	const request = $derived.by(() => {
		const { textEdit } = editor;
		return textEdit?.id === id && textEdit.elementId === undefined ? textEdit : undefined;
	});
	const empty = $derived(!hasInlineContent(node.caption));
</script>

<PanelSection title={m.studio_text_target_caption()} {note}>
	{#if request}
		{#key request}
			<CaptionEditor {request} />
		{/key}
	{:else}
		<button
			type="button"
			class={['caption', { empty }]}
			data-caption-trigger
			aria-label={empty ? m.studio_caption_add_label() : m.studio_edit_caption()}
			disabled={editor.readerPreview}
			onclick={() => session.startTextEdit(id)}
		>
			{empty ? m.studio_caption_add() : toPlainText(node.caption)}
		</button>
	{/if}
</PanelSection>

<style>
	.caption {
		padding: var(--studio-gap-3) var(--studio-gap-4);
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
		color: var(--studio-text);
		line-height: var(--line-height-snug);
		overflow-wrap: anywhere;
		text-align: start;
		cursor: text;
	}

	.caption:hover:not(:disabled) {
		background-color: var(--studio-field-hover);
	}

	.empty {
		color: var(--studio-text-subtle);
	}
</style>
