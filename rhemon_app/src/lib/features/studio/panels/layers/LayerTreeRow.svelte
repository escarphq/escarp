<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import Eye from '@lucide/svelte/icons/eye';
	import Lock from '@lucide/svelte/icons/lock';
	import LockOpen from '@lucide/svelte/icons/lock-open';
	import IconButton from '../../ui/IconButton.svelte';
	import { tooltip } from '../../ui/tooltip.ts';
	import { truncationTitle } from '../truncation-title.ts';
	import type { LayerRow } from '../types.ts';

	interface Props {
		row: LayerRow;
		selected: boolean;
		primary: boolean;
		withinSelection: boolean;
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
		primary,
		withinSelection,
		selectable,
		hovered,
		focusable,
		onclick,
		onkeydown,
		onfocus,
		onpointerenter,
		onpointerleave
	}: Props = $props();

	const VISIBILITY_REASON = m.studio_layers_hiding_reason();
	const LOCKING_REASON = m.studio_layers_locking_reason();
	const FIRST_GUIDED_LEVEL = 1;

	const guideLevels = $derived(
		Array.from(
			{ length: Math.max(row.depth - FIRST_GUIDED_LEVEL, 0) },
			(_, index) => index + FIRST_GUIDED_LEVEL
		)
	);
	const lockedLeaf = $derived(row.locked && !row.hasChildren);
	const lockedDetail = $derived(m.studio_layers_locked_detail({ type: row.typeLabel }));
	const spokenDetails = $derived(
		[
			row.typeLabel,
			row.note?.detail,
			lockedLeaf ? m.studio_layers_not_editable_spoken() : undefined
		]
			.filter(Boolean)
			.join(', ')
	);
</script>

<li
	class={[
		'row',
		{
			selected,
			primary,
			hovered,
			'within-selection': withinSelection && !selected,
			container: row.hasChildren,
			'locked-leaf': lockedLeaf,
			inert: !selectable
		}
	]}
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
	{#each guideLevels as level (level)}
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
	<span class="label" {@attach truncationTitle(row.label)}>{row.label}</span>
	{#if row.note}
		<span
			class="note"
			{@attach tooltip({ label: row.note.label, detail: row.note.detail }, 'right')}
		>
			{row.note.label}
		</span>
	{/if}
	<span class="visually-hidden">, {spokenDetails}</span>
	<span class="actions" data-layer-action>
		<IconButton
			icon={Eye}
			label={m.studio_layers_hide()}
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
				{@attach tooltip({ label: m.studio_layers_not_editable(), detail: lockedDetail }, 'right')}
				aria-hidden="true"
			>
				<Lock class="studio-icon" />
			</span>
		{:else}
			<IconButton
				icon={LockOpen}
				label={m.studio_layers_lock()}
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
		--layer-chevron-size: var(--studio-icon-size-sm);
		--layer-inset: var(--studio-gap-4);

		position: relative;
		display: flex;
		align-items: center;
		gap: var(--studio-gap-3);
		block-size: var(--studio-tree-row-height);
		padding-inline: calc(var(--layer-inset) + var(--layer-depth) * var(--studio-tree-indent))
			var(--studio-gap-2);
		color: var(--studio-text);
		font-size: var(--studio-font-size);
		cursor: default;
		user-select: none;
	}

	.row:focus-visible {
		outline: 1px solid var(--studio-accent);
		outline-offset: -1px;
	}

	.row:hover,
	.hovered {
		background-color: var(--studio-hover);
	}

	.within-selection {
		background-color: var(--studio-selection-row-weak);
	}

	.selected,
	.selected:hover {
		background-color: var(--studio-selection-row);
	}

	.primary::before {
		position: absolute;
		inset-block: var(--studio-gap-2);
		inset-inline-start: 0;
		inline-size: var(--studio-indicator-width);
		border-start-end-radius: var(--studio-indicator-width);
		border-end-end-radius: var(--studio-indicator-width);
		background-color: var(--studio-accent);
		content: '';
	}

	.guide {
		position: absolute;
		inset-block: 0;
		inset-inline-start: calc(
			var(--layer-inset) + var(--guide-level) * var(--studio-tree-indent) +
				var(--layer-chevron-size) / 2
		);
		inline-size: 1px;
		background-color: var(--studio-border);
	}

	.toggle {
		display: grid;
		flex: none;
		place-items: center;
		inline-size: var(--layer-chevron-size);
		block-size: var(--layer-chevron-size);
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
		color: var(--studio-text);
	}

	.label {
		flex: 0 1 auto;
		min-inline-size: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.container .label {
		font-weight: var(--font-weight-medium);
	}

	.locked-leaf .label {
		color: var(--studio-text-muted);
	}

	.note {
		flex: 1 1 0;
		min-inline-size: 0;
		overflow: hidden;
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.actions {
		display: flex;
		flex: none;
		align-items: center;
		margin-inline-start: auto;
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
