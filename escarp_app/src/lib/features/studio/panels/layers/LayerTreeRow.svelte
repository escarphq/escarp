<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import Eye from '@lucide/svelte/icons/eye';
	import Lock from '@lucide/svelte/icons/lock';
	import LockOpen from '@lucide/svelte/icons/lock-open';
	import IconButton from '../../ui/IconButton.svelte';
	import { tooltip } from '../../ui/tooltip.ts';
	import type { LayerRow } from '../types.ts';

	interface Props {
		row: LayerRow;
		selected: boolean;
		selectable: boolean;
		hovered: boolean;
		focusable: boolean;
		onclick: (event: MouseEvent) => void;
		onkeydown: (event: KeyboardEvent) => void;
		onfocus: () => void;
		onpointerenter: () => void;
		onpointerleave: () => void;
	}

	let {
		row,
		selected,
		selectable,
		hovered,
		focusable,
		onclick,
		onkeydown,
		onfocus,
		onpointerenter,
		onpointerleave
	}: Props = $props();

	const VISIBILITY_REASON = 'Hiding layers is planned as document data and not available yet.';
	const LOCKING_REASON = 'Locking layers is planned as document data and not available yet.';

	const levels = $derived(Array.from({ length: row.depth }, (_, level) => level));
	const lockedLeaf = $derived(row.locked && !row.hasChildren);
	const lockedDetail = $derived(
		`${row.typeLabel} cannot be edited in the Canvas editor. Studio keeps it unchanged.`
	);
</script>

<li
	class={['row', { selected, hovered, container: row.hasChildren, inert: !selectable }]}
	role="treeitem"
	aria-level={row.depth + 1}
	aria-posinset={row.position}
	aria-setsize={row.siblings}
	aria-expanded={row.hasChildren ? row.expanded : undefined}
	aria-selected={selectable ? selected : undefined}
	tabindex={focusable ? 0 : -1}
	data-layer-id={row.id}
	style:--layer-depth={row.depth}
	{onclick}
	{onkeydown}
	{onfocus}
	{onpointerenter}
	{onpointerleave}
>
	{#each levels as level (level)}
		<span class="guide" style:--guide-level={level} aria-hidden="true"></span>
	{/each}
	{#if row.hasChildren}
		<span class={['toggle', { expanded: row.expanded }]} data-layer-toggle aria-hidden="true">
			<ChevronRight class="studio-icon" />
		</span>
	{:else}
		<span class="toggle" aria-hidden="true"></span>
	{/if}
	<row.icon class="studio-icon type-icon" aria-hidden="true" />
	<span class="label">{row.label}</span>
	<span class="visually-hidden">, {row.typeLabel}{lockedLeaf ? ', not editable' : ''}</span>
	<span class="actions" data-layer-action>
		<IconButton
			icon={Eye}
			label="Hide layer"
			size="sm"
			placement="right"
			tabindex={-1}
			aria-hidden="true"
			disabled
			reason={VISIBILITY_REASON}
		/>
		{#if lockedLeaf}
			<span
				class="locked"
				{@attach tooltip({ label: 'Not editable', detail: lockedDetail }, 'right')}
				aria-hidden="true"
			>
				<Lock class="studio-icon" />
			</span>
		{:else}
			<IconButton
				icon={LockOpen}
				label="Lock layer"
				size="sm"
				placement="right"
				tabindex={-1}
				aria-hidden="true"
				disabled
				reason={LOCKING_REASON}
			/>
		{/if}
	</span>
</li>

<style>
	.row {
		position: relative;
		display: flex;
		align-items: center;
		gap: var(--studio-gap-3);
		block-size: var(--studio-tree-row-height);
		padding-inline: calc(var(--studio-gap-4) + var(--layer-depth) * var(--studio-tree-indent))
			var(--studio-gap-2);
		color: var(--studio-text);
		font-size: var(--studio-font-size-sm);
		cursor: default;
		user-select: none;
	}

	.row:hover,
	.hovered {
		background-color: var(--studio-hover);
	}

	.selected,
	.selected:hover {
		background-color: var(--studio-selection-row);
	}

	.guide {
		position: absolute;
		inset-block: 0;
		inset-inline-start: calc(
			var(--studio-gap-4) + var(--guide-level) * var(--studio-tree-indent) +
				var(--studio-icon-size-sm) / 2
		);
		inline-size: 1px;
		background-color: var(--studio-border);
	}

	.toggle {
		display: grid;
		flex: none;
		place-items: center;
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
		margin-inline-end: calc(var(--studio-gap-1) * -1);
		color: var(--studio-text-subtle);
	}

	.toggle:hover {
		color: var(--studio-text);
	}

	.toggle :global(.studio-icon) {
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
		transition: transform var(--studio-duration) var(--easing-standard);
	}

	.toggle.expanded :global(.studio-icon) {
		transform: rotate(90deg);
	}

	.row :global(.type-icon) {
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
		color: var(--studio-text-subtle);
	}

	.selected :global(.type-icon) {
		color: var(--studio-accent-text);
	}

	.label {
		flex: 1;
		min-inline-size: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.container .label {
		font-weight: var(--font-weight-medium);
	}

	.inert:not(.container) .label {
		color: var(--studio-text-muted);
	}

	.actions {
		display: flex;
		flex: none;
		align-items: center;
	}

	.actions > :global(.icon-button) {
		display: none;
	}

	.row:hover .actions > :global(.icon-button),
	.row:focus-visible .actions > :global(.icon-button) {
		display: inline-grid;
	}

	.locked {
		display: grid;
		place-items: center;
		inline-size: var(--studio-control-height-sm);
		block-size: var(--studio-control-height-sm);
		color: var(--studio-text-subtle);
	}

	.locked :global(.studio-icon) {
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
	}
</style>
