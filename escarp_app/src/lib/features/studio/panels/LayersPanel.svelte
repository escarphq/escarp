<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { BringToFront, ChevronDown, ChevronUp, Lock, SendToBack } from '@lucide/svelte';
	import { tick } from 'svelte';
	import type { NodeId } from '#lib/features/documents/types.ts';
	import type { LayerPlacement, LayerShift } from '../canvas/layers.ts';
	import PanelButton from './PanelButton.svelte';
	import { focusItem, moveFocusIndex } from './roving-focus.ts';
	import StudioPanel from './StudioPanel.svelte';
	import type { ElementEntry, SelectionMode } from './types.ts';

	interface Props {
		layers: readonly ElementEntry[];
		selectedIds: readonly NodeId[];
		editable: boolean;
		emptyMessage: string;
		onselect: (id: NodeId, mode: SelectionMode) => void;
		onshift: (shift: LayerShift) => void;
		onplace: (anchorId: NodeId, placement: LayerPlacement) => void;
	}

	let { layers, selectedIds, editable, emptyMessage, onselect, onshift, onplace }: Props = $props();

	const listId = $props.id();

	let list: HTMLUListElement | undefined = $state();
	let activeId = $state<NodeId | undefined>();
	let dropTarget = $state<{ id: NodeId; placement: LayerPlacement } | undefined>();

	const canShift = $derived(
		editable && layers.some((layer) => selectedIds.includes(layer.id) && !layer.locked)
	);
	const focusIndex = $derived(
		Math.max(
			layers.findIndex((layer) => layer.id === activeId),
			0
		)
	);

	function selectLayer(index: number, mode: SelectionMode) {
		const layer = layers[index];
		activeId = layer?.id;
		if (layer && !layer.locked) onselect(layer.id, mode);
	}

	function handleKeydown(event: KeyboardEvent) {
		if (event.altKey && (event.key === 'ArrowUp' || event.key === 'ArrowDown')) {
			event.preventDefault();
			event.stopPropagation();
			if (!canShift) return;
			onshift(event.key === 'ArrowUp' ? 'forward' : 'backward');
			void tick().then(() => focusItem(list, focusIndex));
			return;
		}
		if (event.key === ' ' || event.key === 'Enter') {
			event.preventDefault();
			event.stopPropagation();
			selectLayer(focusIndex, event.ctrlKey || event.metaKey ? 'toggle' : 'replace');
			return;
		}
		const next = moveFocusIndex(event.key, focusIndex, layers.length);
		if (next === undefined) return;
		event.preventDefault();
		event.stopPropagation();
		selectLayer(next, event.shiftKey ? 'add' : 'replace');
		focusItem(list, next);
	}

	function handleClick(event: MouseEvent, index: number) {
		selectLayer(index, event.shiftKey || event.ctrlKey || event.metaKey ? 'toggle' : 'replace');
	}

	function handleDragStart(event: DragEvent, layer: ElementEntry) {
		if (!selectedIds.includes(layer.id)) onselect(layer.id, 'replace');
		event.dataTransfer?.setData('text/plain', layer.id);
	}

	function handleDragOver(event: DragEvent, layer: ElementEntry) {
		if (!editable) return;
		event.preventDefault();
		const target = event.currentTarget as HTMLElement;
		const placement = event.offsetY < target.offsetHeight / 2 ? 'above' : 'below';
		dropTarget = { id: layer.id, placement };
	}

	function handleDrop(event: DragEvent) {
		event.preventDefault();
		if (dropTarget) onplace(dropTarget.id, dropTarget.placement);
		dropTarget = undefined;
	}
</script>

<StudioPanel title="Layers">
	{#snippet actions()}
		<PanelButton
			label="Bring to front"
			icon={BringToFront}
			disabled={!canShift}
			onclick={() => onshift('front')}
		/>
		<PanelButton
			label="Bring forward"
			icon={ChevronUp}
			disabled={!canShift}
			onclick={() => onshift('forward')}
		/>
		<PanelButton
			label="Send backward"
			icon={ChevronDown}
			disabled={!canShift}
			onclick={() => onshift('backward')}
		/>
		<PanelButton
			label="Send to back"
			icon={SendToBack}
			disabled={!canShift}
			onclick={() => onshift('back')}
		/>
	{/snippet}
	{#if layers.length === 0}
		<p class="empty">{emptyMessage}</p>
	{:else}
		<ul
			bind:this={list}
			id={listId}
			class="layers"
			role="listbox"
			aria-label="Layers, topmost first"
			aria-multiselectable="true"
			tabindex="-1"
		>
			{#each layers as layer, index (layer.id)}
				{@const selected = selectedIds.includes(layer.id)}
				<li
					class={[
						'layer',
						{ selected, locked: layer.locked },
						dropTarget?.id === layer.id && `drop-${dropTarget.placement}`
					]}
					role="option"
					aria-selected={selected}
					aria-disabled={layer.locked || undefined}
					tabindex={index === focusIndex ? 0 : -1}
					data-roving-item
					draggable={editable && !layer.locked}
					onclick={(event) => handleClick(event, index)}
					onkeydown={handleKeydown}
					onfocus={() => (activeId = layer.id)}
					ondragstart={(event) => handleDragStart(event, layer)}
					ondragover={(event) => handleDragOver(event, layer)}
					ondragleave={() => (dropTarget = undefined)}
					ondrop={handleDrop}
				>
					<layer.icon class="icon" aria-hidden="true" />
					<span class="label">{layer.label}</span>
					<span class="visually-hidden">, {layer.typeLabel}</span>
					{#if layer.locked}
						<Lock class="icon lock" aria-label="Locked" />
					{/if}
				</li>
			{/each}
		</ul>
	{/if}
</StudioPanel>

<style>
	.layers {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.layer {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		min-block-size: var(--size-control-sm);
		padding-inline: var(--space-4) var(--space-3);
		border-block: var(--border-width-thick) solid transparent;
		font-size: var(--font-size-sm);
		cursor: default;
	}

	.layer:hover {
		background-color: var(--color-surface-muted);
	}

	.layer:focus-visible {
		outline-offset: calc(-1 * var(--border-width-thick));
	}

	.selected,
	.selected:hover {
		background-color: color-mix(in oklch, var(--color-accent) 16%, transparent);
	}

	.locked {
		color: var(--color-text-muted);
	}

	.drop-above {
		border-block-start-color: var(--color-accent);
	}

	.drop-below {
		border-block-end-color: var(--color-accent);
	}

	.label {
		flex: 1;
		min-inline-size: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.layer :global(.icon) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		color: var(--color-text-muted);
	}

	.empty {
		padding: var(--space-2) var(--space-4);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
