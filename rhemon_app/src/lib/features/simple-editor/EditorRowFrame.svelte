<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import EllipsisVertical from '@lucide/svelte/icons/ellipsis-vertical';
	import Lock from '@lucide/svelte/icons/lock';
	import { m } from '#lib/paraglide/messages.js';
	import type { Snippet } from 'svelte';
	import type { ActionMenuEntry } from './action-menu.ts';
	import ActionMenu from './ActionMenu.svelte';
	import type { EditorRow } from './outline.ts';
	import { getSimpleEditor } from './simple-editor.svelte.ts';
	import { isRowLocked } from './structure.ts';

	interface Props {
		row: EditorRow;
		actionsLabel?: string;
		actions?: () => readonly ActionMenuEntry[];
		children: Snippet;
	}

	const RULED_LEVEL = 2;

	let { row, actionsLabel, actions, children }: Props = $props();

	const simple = getSimpleEditor();

	const ruled = $derived(row.kind === 'heading' && row.level === RULED_LEVEL);
	const locked = $derived(isRowLocked(simple.outline, row));

	function remember() {
		if (row.kind !== 'uneditable') simple.remember(row.id);
	}
</script>

<div
	class={['row', row.kind, { grouped: row.grouped, ruled }]}
	data-row-key={row.key}
	data-row-kind={row.kind}
	onfocusin={remember}
>
	<div class="content">
		{@render children()}
		{#if locked}
			<p class="locked-note" data-locked-note>
				<Lock class="studio-icon" aria-hidden="true" />
				{m.simple_locked_canvas()}
			</p>
		{/if}
	</div>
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
		grid-template-columns: minmax(0, 1fr) var(--size-control-sm);
		gap: var(--space-2);
	}

	.content {
		min-inline-size: 0;
	}

	.locked-note {
		display: flex;
		align-items: center;
		gap: var(--space-1);
		margin: var(--space-1) 0 0;
		color: var(--color-text-muted);
		font-size: var(--font-size-xs);
	}

	.locked-note :global(.studio-icon) {
		inline-size: var(--font-size-xs);
		block-size: var(--font-size-xs);
	}

	.grouped .content {
		padding-inline-start: var(--space-4);
	}

	.heading {
		margin-block-start: var(--space-2);
	}

	.heading:first-child {
		margin-block-start: 0;
	}

	.ruled {
		margin-block-start: var(--space-4);
	}

	.ruled .content {
		padding-block-start: var(--space-3);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.ruled .actions {
		padding-block-start: var(--space-2);
	}

	.actions {
		--studio-control-height: var(--size-control-sm);
		--studio-icon-size: var(--size-icon);

		display: grid;
		align-content: start;
	}

	@media (width < 48rem) {
		.row {
			gap: 0;
			margin-inline-end: calc(-1 * var(--space-3));
		}
	}

	@media (hover: hover) {
		.actions {
			opacity: 0;
			transition: opacity var(--duration-fast) var(--easing-standard);
		}

		.row:hover .actions,
		.row:focus-within .actions {
			opacity: 1;
		}
	}
</style>
