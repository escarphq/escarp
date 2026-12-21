<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { hasInlineContent, toPlainText } from '#lib/features/documents/content.ts';
	import type { FactPart } from '#lib/features/documents/facts.ts';
	import type { FactEntry, NodeId } from '#lib/features/documents/types.ts';
	import CaptionEditor from '../inspector/CaptionEditor.svelte';
	import { getStudioSession } from '../session/studio-session.svelte.ts';

	interface Props {
		id: NodeId;
		entry: FactEntry;
		part: FactPart;
		position: number;
		onreturn: () => void;
	}

	let { id, entry, part, position, onreturn }: Props = $props();

	const session = getStudioSession();
	const { editor } = session;

	const request = $derived.by(() => {
		const { textEdit } = editor;
		return textEdit?.id === id && textEdit.elementId === entry.id && textEdit.part === part
			? textEdit
			: undefined;
	});
	const empty = $derived(!hasInlineContent(entry[part]));
	const text = $derived(toPlainText(entry[part]));
	const placeholder = $derived(part === 'label' ? m.studio_facts_label() : m.studio_facts_value());
	const name = $derived(
		part === 'label' ? m.studio_facts_label_of({ position }) : m.studio_facts_value_of({ position })
	);
</script>

{#if request}
	{#key request}
		<CaptionEditor {request} lines={1} returnFocus={onreturn} />
	{/key}
{:else}
	<button
		type="button"
		class={['field', part, { empty }]}
		data-fact-entry={entry.id}
		data-fact-part={part}
		aria-label={text === '' ? name : `${name}: ${text}`}
		disabled={editor.readerPreview}
		onclick={() => session.startFactEdit(id, entry.id, part)}
	>
		{empty ? placeholder : text}
	</button>
{/if}

<style>
	.field {
		min-block-size: var(--studio-field-height);
		padding: var(--studio-gap-3) var(--studio-gap-4);
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
		color: var(--studio-text);
		line-height: var(--line-height-snug);
		overflow-wrap: anywhere;
		text-align: start;
		cursor: text;
	}

	.field:hover:not(:disabled) {
		background-color: var(--studio-field-hover);
	}

	.label {
		color: var(--studio-text-muted);
		font-weight: var(--font-weight-medium);
	}

	.empty {
		color: var(--studio-text-subtle);
		font-weight: inherit;
	}
</style>
