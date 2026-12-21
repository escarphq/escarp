<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { createCitationLabeler } from './citation-marks.ts';
	import EditableField from './EditableField.svelte';
	import EditorRowFrame from './EditorRowFrame.svelte';
	import { isEmptyText } from './insertion.ts';
	import type { BlockRow } from './outline.ts';
	import { listBlockActions } from './row-actions.ts';
	import { getSimpleEditor } from './simple-editor.svelte.ts';
	import StaticBlocks from './StaticBlocks.svelte';

	interface Props {
		row: BlockRow;
	}

	let { row }: Props = $props();

	const simple = getSimpleEditor();

	const node = $derived(simple.session.document.nodes[row.id]);
	const labelCitation = $derived(createCitationLabeler(simple.session.document));
</script>

<EditorRowFrame
	{row}
	actionsLabel={m.simple_row_text_actions()}
	actions={() => listBlockActions(simple, row)}
>
	<EditableField
		target={{ id: row.id }}
		class="body-text"
		label={m.studio_element_text()}
		placeholder={m.simple_text_placeholder()}
		empty={isEmptyText(node)}
		multiline
	>
		<StaticBlocks blocks={node.blocks} {labelCitation} />
	</EditableField>
</EditorRowFrame>
