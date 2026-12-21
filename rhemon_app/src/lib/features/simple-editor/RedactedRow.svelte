<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ShieldOff from '@lucide/svelte/icons/shield-off';
	import { m } from '#lib/paraglide/messages.js';
	import EditorRowFrame from './EditorRowFrame.svelte';
	import type { BlockRow } from './outline.ts';
	import { listBlockActions } from './row-actions.ts';
	import { getSimpleEditor } from './simple-editor.svelte.ts';

	interface Props {
		row: BlockRow;
	}

	let { row }: Props = $props();

	const simple = getSimpleEditor();
</script>

<EditorRowFrame
	{row}
	actionsLabel={m.simple_row_redacted_actions()}
	actions={() => listBlockActions(simple, row)}
>
	<p class="redacted">
		<ShieldOff class="studio-icon" aria-hidden="true" />
		{m.studio_element_redacted()}
	</p>
</EditorRowFrame>

<style>
	.redacted {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		padding: var(--space-3) var(--space-4);
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-md);
		color: var(--color-text-muted);
		font-family: var(--font-family-sans);
		font-size: var(--font-size-sm);
	}
</style>
