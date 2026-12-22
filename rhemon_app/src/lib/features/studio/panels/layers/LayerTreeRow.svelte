<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import Eye from '@lucide/svelte/icons/eye';
	import Lock from '@lucide/svelte/icons/lock';
	import LockOpen from '@lucide/svelte/icons/lock-open';
	import PencilOff from '@lucide/svelte/icons/pencil-off';
	import type { HTMLLiAttributes } from 'svelte/elements';
	import { MAX_NODE_NAME_LENGTH } from '#lib/features/documents/limits.ts';
	import type { LayerView } from '../../session/studio-preferences.ts';
	import IconButton from '../../ui/IconButton.svelte';
	import { tooltip } from '../../ui/tooltip.ts';
	import { truncationTitle } from '../truncation-title.ts';
	import type { DropZone, LayerRow } from '../types.ts';

	interface Props {
		row: LayerRow;
		view: LayerView;
		selected: boolean;
		primary: boolean;
		withinSelection: boolean;
		selectable: boolean;
		hovered: boolean;
		focusable: boolean;
		renaming: boolean;
		drop: DropZone | undefined;
		drag: Pick<
			HTMLLiAttributes,
			'draggable' | 'ondragstart' | 'ondragover' | 'ondragleave' | 'ondrop' | 'ondragend'
		>;
		onclick: (event: MouseEvent) => void;
		ondblclick: (event: MouseEvent) => void;
		onkeydown: (event: KeyboardEvent) => void;
		onfocus: () => void;
		onpointerenter: () => void;
		onpointerleave: () => void;
		ontogglelock: () => void;
		onrename: (value: string) => void;
		oncancelrename: () => void;
	}

	let {
		row,
		view,
		selected,
		primary,
		withinSelection,
		selectable,
		hovered,
		focusable,
		renaming,
		drop,
		drag,
		onclick,
		ondblclick,
		onkeydown,
		onfocus,
		onpointerenter,
		onpointerleave,
		ontogglelock,
		onrename,
		oncancelrename
	}: Props = $props();

	const VISIBILITY_REASON = m.studio_layers_hiding_reason();
	const FIRST_GUIDED_LEVEL = 1;
	const hintId = $props.id();

	const guideLevels = $derived(
		Array.from(
			{ length: Math.max(row.depth - FIRST_GUIDED_LEVEL, 0) },
			(_, index) => index + FIRST_GUIDED_LEVEL
		)
	);
	const uneditableLeaf = $derived(row.uneditable && !row.hasChildren);
	const uneditableDetail = $derived(m.studio_layers_uneditable_detail({ type: row.typeLabel }));
	const unstacked = $derived(view === 'stacking' && row.parentId !== undefined && !row.stack);
	const note = $derived(
		row.note ??
			(unstacked
				? { label: m.studio_layers_unstacked_label(), detail: m.studio_layers_unstacked_detail() }
				: undefined)
	);
	const stackDetail = $derived(
		row.stack && view === 'reading' ? m.studio_layers_stack_detail(row.stack) : undefined
	);
	const spokenDetails = $derived(
		[
			row.typeLabel,
			note?.detail,
			stackDetail,
			row.lock ? m.studio_layers_locked_spoken() : undefined,
			uneditableLeaf ? m.studio_layers_not_editable_spoken() : undefined
		]
			.filter(Boolean)
			.join(', ')
	);

	let committed = false;

	const startRename = (input: HTMLInputElement) => {
		committed = false;
		input.focus();
		input.select();
	};

	function finishRename(input: HTMLInputElement) {
		if (committed) return;
		committed = true;
		onrename(input.value);
	}

	function handleRenameKeydown(event: KeyboardEvent) {
		const input = event.currentTarget as HTMLInputElement;
		if (event.key === 'Enter') {
			event.preventDefault();
			finishRename(input);
		} else if (event.key === 'Escape') {
			event.preventDefault();
			committed = true;
			oncancelrename();
		}
	}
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
			'uneditable-leaf': uneditableLeaf,
			locked: row.lock !== undefined,
			inert: !selectable,
			[`drop-${drop}`]: drop !== undefined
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
	{...drag}
	{onclick}
	{ondblclick}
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
	{#if renaming}
		<input
			class="rename"
			type="text"
			value={row.label}
			maxlength={MAX_NODE_NAME_LENGTH}
			aria-label={m.studio_layers_rename_label()}
			aria-describedby={hintId}
			data-layer-action
			{@attach startRename}
			{@attach tooltip(
				{ label: m.studio_layers_rename_label(), detail: m.studio_layers_rename_hint() },
				'right'
			)}
			onkeydown={handleRenameKeydown}
			onblur={(event) => finishRename(event.currentTarget)}
		/>
		<span id={hintId} class="visually-hidden">{m.studio_layers_rename_hint()}</span>
	{:else}
		<span class="label" {@attach truncationTitle(row.label)}>{row.label}</span>
	{/if}
	{#if note && !renaming}
		<span class="note" {@attach tooltip({ label: note.label, detail: note.detail }, 'right')}>
			{note.label}
		</span>
	{/if}
	<span class="visually-hidden">, {spokenDetails}</span>
	<span class="actions" data-layer-action>
		{#if row.stack && view === 'reading'}
			<span
				class="stack"
				aria-hidden="true"
				{@attach tooltip({ label: stackDetail ?? '' }, 'right')}
			>
				{m.studio_layers_stack_position(row.stack)}
			</span>
		{/if}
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
		{#if row.lockable && row.lock !== 'inherited'}
			<IconButton
				class={row.lock === 'own' ? 'pinned' : undefined}
				icon={row.lock === 'own' ? Lock : LockOpen}
				label={row.lock === 'own' ? m.studio_layers_unlock() : m.studio_layers_lock()}
				pressed={row.lock === 'own'}
				size="sm"
				placement="right"
				tabindex={-1}
				aria-hidden="true"
				data-layer-lock
				onclick={ontogglelock}
			/>
		{:else if row.lock === 'inherited'}
			<span
				class="indicator"
				aria-hidden="true"
				{@attach tooltip({ label: m.studio_layers_locked_inherited() }, 'right')}
			>
				<Lock class="studio-icon" />
			</span>
		{:else if uneditableLeaf}
			<span
				class="indicator"
				{@attach tooltip(
					{ label: m.studio_layers_not_editable(), detail: uneditableDetail },
					'right'
				)}
				aria-hidden="true"
			>
				<PencilOff class="studio-icon" />
			</span>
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

	.drop-before::after,
	.drop-after::after {
		position: absolute;
		inset-inline: calc(var(--layer-inset) + var(--layer-depth) * var(--studio-tree-indent)) 0;
		block-size: 2px;
		background-color: var(--studio-accent);
		content: '';
		pointer-events: none;
	}

	.drop-before::after {
		inset-block-start: -1px;
	}

	.drop-after::after {
		inset-block-end: -1px;
	}

	.drop-into {
		outline: 2px solid var(--studio-accent);
		outline-offset: -2px;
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

	.rename {
		flex: 1 1 auto;
		min-inline-size: 0;
		block-size: var(--studio-control-height-sm);
		padding-inline: var(--studio-gap-2);
		border: 1px solid var(--studio-accent);
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
		color: var(--studio-text);
		font: inherit;
	}

	.container .label {
		font-weight: var(--font-weight-medium);
	}

	.uneditable-leaf .label,
	.locked .label {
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

	.actions > :global(.icon-button.pinned),
	.row:hover .actions > :global(.icon-button),
	.row:focus-visible .actions > :global(.icon-button) {
		display: inline-grid;
	}

	.stack {
		padding-inline: var(--studio-gap-2);
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		font-variant-numeric: tabular-nums;
	}

	.indicator {
		display: grid;
		place-items: center;
		inline-size: var(--studio-control-height-sm);
		block-size: var(--studio-control-height-sm);
		color: var(--studio-text-subtle);
	}

	.indicator :global(.studio-icon) {
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
	}
</style>
