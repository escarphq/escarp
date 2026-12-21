<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import EllipsisVertical from '@lucide/svelte/icons/ellipsis-vertical';
	import type { Snippet } from 'svelte';
	import type { ActionMenuEntry } from './action-menu.ts';
	import ActionMenu from './ActionMenu.svelte';
	import type { EditorRow } from './outline.ts';
	import { getSimpleEditor } from './simple-editor.svelte.ts';

	interface Props {
		row: EditorRow;
		actionsLabel?: string;
		actions?: () => readonly ActionMenuEntry[];
		children: Snippet;
	}

	let { row, actionsLabel, actions, children }: Props = $props();

	const simple = getSimpleEditor();

	function remember() {
		if (row.kind !== 'locked') simple.remember(row.id);
	}
</script>

<div
	class={['row', row.kind, { grouped: row.grouped }]}
	data-row-key={row.key}
	data-row-kind={row.kind}
	onfocusin={remember}
>
	<div class="content">{@render children()}</div>
	{#if actions && actionsLabel !== undefined}
		<div class="actions">
			<ActionMenu
				icon={EllipsisVertical}
				label={actionsLabel}
				align="end"
				entries={actions}
				data-row-actions
			/>
		</div>
	{/if}
</div>

<style>
	.row {
		display: grid;
		grid-template-columns: minmax(0, 1fr) var(--size-control);
		gap: var(--space-2);
	}

	.content {
		min-inline-size: 0;
	}

	.grouped .content {
		padding-inline-start: var(--space-3);
		border-inline-start: var(--border-width-thick) solid var(--color-border);
	}

	.heading {
		margin-block-start: var(--space-4);
	}

	.heading:first-child {
		margin-block-start: 0;
	}

	.actions {
		display: grid;
		align-content: start;
	}

	@media (hover: hover) {
		.actions {
			opacity: 0.6;
			transition: opacity var(--duration-fast) var(--easing-standard);
		}

		.row:hover .actions,
		.row:focus-within .actions {
			opacity: 1;
		}
	}
</style>
