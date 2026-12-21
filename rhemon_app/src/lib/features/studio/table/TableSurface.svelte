<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { onMount, untrack } from 'svelte';
	import { generateUuidV7 } from '#lib/features/documents/ids.ts';
	import type { Point } from '../canvas/geometry.ts';
	import CellText from './CellText.svelte';
	import { readCopiedCells, writeCopiedCells } from './table-clipboard.ts';
	import { TableDrag } from './table-drag.svelte.ts';
	import type { TableEditor } from './table-editor.svelte.ts';
	import {
		findCellElement,
		findSlot,
		findTableRegion,
		measureArea,
		measureTable,
		toLocalPoint,
		type TableGeometry
	} from './table-geometry.ts';
	import { handleRangeKey, startTyping } from './table-keys.ts';
	import { listLineEntries, listTableEntries } from './table-menu.ts';
	import type { TableAxis } from './table-model.ts';
	import { readColumnShares } from './table-widths.ts';
	import TableGrips from './TableGrips.svelte';
	import TableMenu from './TableMenu.svelte';

	interface Props {
		table: TableEditor;
		container: HTMLElement;
		revision?: unknown;
		isPanning?: () => boolean;
		isTextHeld?: () => boolean;
		onleave: () => void;
	}

	interface MenuRequest {
		x: number;
		y: number;
		axis: TableAxis | undefined;
	}

	const CELL_EDITOR = '.studio-cell-editor';
	const FOCUS_SCOPE = `[data-table-editor], [data-text-format-bar], ${CELL_EDITOR}`;
	const PRIMARY_BUTTON = 0;

	let {
		table,
		container,
		revision,
		isPanning = () => false,
		isTextHeld = () => false,
		onleave
	}: Props = $props();

	let surface: HTMLDivElement | undefined = $state();
	let geometry = $state.raw<TableGeometry | undefined>();
	let menu = $state.raw<MenuRequest | undefined>();

	const region = untrack(() => findTableRegion(container, table.id));
	const drag = untrack(() => new TableDrag(table));

	const request = $derived(table.text.request);
	const highlight = $derived(geometry && table.range && measureArea(geometry, table.range));
	const editedBox = $derived(geometry && request && highlight);
	const cellsTop = $derived(geometry?.rows[0] ?? 0);
	const cellsBottom = $derived(geometry?.rows.at(-1) ?? 0);
	const opening = $derived.by(() => {
		if (!geometry || !editedBox) return undefined;
		const { x, y, width, height } = editedBox;
		const outer = `M0 0H${geometry.width}V${cellsBottom - cellsTop}H0Z`;
		return `path(evenodd, "${outer}M${x} ${y - cellsTop}h${width}v${height}h${-width}Z")`;
	});
	const borders = $derived(geometry?.columns.slice(1, -1) ?? []);
	const borderShares = $derived(drag.describeBorder());
	const announcement = $derived(table.notice ?? table.describePosition());

	function measure() {
		const { node } = table;
		geometry = region && node ? measureTable(region, container, readColumnShares(node)) : undefined;
	}

	$effect(() => {
		void [table.node, revision];
		measure();
	});

	$effect(() => {
		const { focusCell } = table;
		if (focusCell) untrack(() => scrollToCell(focusCell.cell.id));
	});

	onMount(() => {
		if (!region) {
			onleave();
			return;
		}
		const observer = new ResizeObserver(measure);
		observer.observe(region);
		if (region.firstElementChild) observer.observe(region.firstElementChild);
		region.addEventListener('scroll', measure);
		region.addEventListener('pointerdown', startInText);
		focusSurface();
		startEditing();
		return () => {
			observer.disconnect();
			region.removeEventListener('scroll', measure);
			region.removeEventListener('pointerdown', startInText);
		};
	});

	function startEditing() {
		measure();
		const { start } = table;
		if (!geometry) return;
		const slot = start
			? findSlot(
					geometry,
					toLocalPoint(geometry, readPoint({ clientX: start.x, clientY: start.y }))
				)
			: { row: 0, column: 0 };
		const target = table.placedAt(slot);
		if (target) table.edit(target, start ? undefined : 'end', start);
	}

	function scrollToCell(cellId: string) {
		const cell = region && findCellElement(region, cellId);
		if (!region || !cell || region.scrollWidth <= region.clientWidth) return;
		const box = cell.getBoundingClientRect();
		const view = region.getBoundingClientRect();
		const scale = view.width / region.offsetWidth;
		const before = Math.min(box.left - view.left, 0);
		const after = Math.max(box.right - view.right, 0);
		region.scrollLeft += (before || after) / scale;
	}

	function focusSurface() {
		surface?.focus({ preventScroll: true });
	}

	export function returnFocus() {
		if (table.textEditor && request) table.textEditor.view.focus();
		else focusSurface();
	}

	function readPoint({ clientX, clientY }: Pick<PointerEvent, 'clientX' | 'clientY'>): Point {
		const corner = container.getBoundingClientRect();
		return { x: clientX - corner.left, y: clientY - corner.top };
	}

	function accepts(event: PointerEvent): boolean {
		return event.button === PRIMARY_BUTTON && !isPanning() && !drag.active;
	}

	function capture(event: PointerEvent) {
		event.preventDefault();
		focusSurface();
		surface?.setPointerCapture(event.pointerId);
	}

	function isInText(target: EventTarget | null): boolean {
		return target instanceof Element && target.closest(CELL_EDITOR) !== null;
	}

	function startCells(event: PointerEvent) {
		if (!accepts(event) || !geometry) return;
		const local = toLocalPoint(geometry, readPoint(event));
		drag.startCells(event.pointerId, local, geometry, event.shiftKey);
		capture(event);
	}

	function startInText(event: PointerEvent) {
		if (!accepts(event) || !geometry) return;
		const beside = !isInText(event.target);
		if (beside) {
			event.preventDefault();
			table.textEditor?.focusAt({ x: event.clientX, y: event.clientY });
		} else if (event.shiftKey) return;
		drag.startInText(event.pointerId, toLocalPoint(geometry, readPoint(event)), geometry);
	}

	function startBorder(event: PointerEvent, border: number) {
		if (!accepts(event) || !geometry) return;
		event.stopPropagation();
		drag.startBorder(event.pointerId, toLocalPoint(geometry, readPoint(event)), border);
		capture(event);
	}

	function startLines(event: PointerEvent, axis: TableAxis, index: number) {
		if (!accepts(event) || !geometry) return;
		const local = toLocalPoint(geometry, readPoint(event));
		drag.startLines(event.pointerId, local, axis, index, event.shiftKey);
		capture(event);
	}

	function continueDrag(event: PointerEvent) {
		if (!geometry || !drag.active) return;
		if (!drag.move(event.pointerId, readPoint(event), geometry)) return;
		if (surface?.hasPointerCapture(event.pointerId)) return;
		focusSurface();
		surface?.setPointerCapture(event.pointerId);
	}

	function finishDrag(event: PointerEvent) {
		if (drag.finish(event.pointerId) !== 'click' || !table.focusCell) return;
		table.edit(table.focusCell, undefined, { x: event.clientX, y: event.clientY });
	}

	function handleKeydown(event: KeyboardEvent) {
		if (event.key === 'Escape' && drag.cancel()) {
			event.preventDefault();
			return;
		}
		if (event.target !== surface || drag.active) return;
		if (handleRangeKey(table, event, onleave)) event.preventDefault();
		else if (startTyping(table, event)) event.stopPropagation();
	}

	function copyCells(event: ClipboardEvent) {
		if (!table.range || !event.clipboardData || event.target !== surface) return false;
		event.preventDefault();
		writeCopiedCells(event.clipboardData, table.cells, table.range, table.text.listIdentities());
		return true;
	}

	function pasteCells(event: ClipboardEvent) {
		if (!event.clipboardData || event.target !== surface) return;
		event.preventDefault();
		const pasted = readCopiedCells(event.clipboardData, {
			createId: generateUuidV7,
			identities: table.text.listIdentities()
		});
		if (pasted) table.paste(pasted);
	}

	function openMenu(event: MouseEvent, axis?: TableAxis, index?: number) {
		event.preventDefault();
		event.stopPropagation();
		if (!geometry) return;
		if (axis !== undefined && index !== undefined) {
			const { start, count } = table.linesOf(axis);
			const selected = table.coversLines(axis) && index >= start && index < start + count;
			if (!selected) table.selectLines(axis, index);
		} else {
			const placed = table.placedAt(findSlot(geometry, toLocalPoint(geometry, readPoint(event))));
			if (placed && !(table.range && table.cells.includes(placed))) table.select(placed);
		}
		menu = { x: event.clientX, y: event.clientY, axis };
	}

	function closeMenu() {
		menu = undefined;
		returnFocus();
	}

	function handleFocusOut(event: FocusEvent) {
		const isInside = (target: EventTarget | null) =>
			target instanceof Element && target.closest(FOCUS_SCOPE) !== null;
		if (isInside(event.relatedTarget)) return;
		queueMicrotask(() => {
			if (isTextHeld()) return;
			if (document.hasFocus() && !isInside(document.activeElement)) table.text.finish();
		});
	}
</script>

<svelte:window
	onpointermove={continueDrag}
	onpointerup={finishDrag}
	onpointercancel={() => drag.cancel()}
/>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
	bind:this={surface}
	class={['surface', { resizing: drag.border !== undefined }]}
	role="application"
	tabindex="-1"
	aria-label={m.studio_table_surface_label()}
	data-table-editor
	style:left="{geometry?.origin.x ?? 0}px"
	style:top="{geometry?.origin.y ?? 0}px"
	style:inline-size="{geometry?.width ?? 0}px"
	style:block-size="{geometry?.height ?? 0}px"
	style:rotate="{geometry?.rotation ?? 0}deg"
	onkeydown={handleKeydown}
	oncopy={copyCells}
	oncut={(event) => {
		if (copyCells(event)) table.clear();
	}}
	onpaste={pasteCells}
>
	<p class="visually-hidden" role="status">{announcement}</p>
	{#if geometry}
		<div
			class="cells"
			role="presentation"
			style:top="{cellsTop}px"
			style:block-size="{cellsBottom - cellsTop}px"
			style:clip-path={opening}
			onpointerdown={startCells}
			oncontextmenu={(event) => openMenu(event)}
		></div>
		<div
			class="borders"
			role="presentation"
			style:top="{cellsTop}px"
			style:block-size="{cellsBottom - cellsTop}px"
			oncontextmenu={(event) => openMenu(event)}
		>
			{#each borders as position, index (index)}
				<div
					class={['border', { active: drag.border === index + 1 }]}
					role="presentation"
					style:left="{position}px"
					onpointerdown={(event) => startBorder(event, index + 1)}
				>
					{#if drag.border === index + 1 && borderShares}
						<span class="shares">{borderShares.before} % | {borderShares.after} %</span>
					{/if}
				</div>
			{/each}
		</div>
		{#if highlight}
			<div class="clip">
				<div
					class={['highlight', { range: table.cells.length > 1 || !request }]}
					style:left="{highlight.x}px"
					style:top="{highlight.y}px"
					style:inline-size="{highlight.width}px"
					style:block-size="{highlight.height}px"
				></div>
			</div>
		{/if}
		<TableGrips
			{table}
			{geometry}
			viewportHeight={container.clientHeight}
			dropLine={drag.dropLine}
			onlinedown={startLines}
			onlinemenu={openMenu}
		/>
	{/if}
</div>

{#if request && region}
	{#key request}
		<CellText {table} {request} {region} returnFocus={focusSurface} onfocusout={handleFocusOut} />
	{/key}
{/if}

{#if menu}
	<TableMenu
		entries={menu.axis ? listLineEntries(table, menu.axis) : listTableEntries(table)}
		label={m.studio_element_table()}
		x={menu.x}
		y={menu.y}
		onclose={closeMenu}
	/>
{/if}

<style>
	.surface {
		position: absolute;
		z-index: var(--studio-layer-overlay);
		direction: ltr;
		transform-origin: 0 0;
		outline: none;
		pointer-events: none;
	}

	.cells,
	.borders {
		position: absolute;
		inset-inline: 0;
		overflow: hidden;
	}

	.cells {
		cursor: cell;
		pointer-events: auto;
		touch-action: none;
	}

	.border {
		position: absolute;
		inset-block: 0;
		inline-size: 9px;
		translate: -50%;
		cursor: col-resize;
		pointer-events: auto;
		touch-action: none;
	}

	.border::after {
		content: '';
		position: absolute;
		inset-block: 0;
		inset-inline-start: calc(50% - 1px);
		inline-size: 2px;
		background-color: var(--studio-accent);
		opacity: 0;
		transition: opacity var(--studio-duration) linear;
	}

	.border:hover::after,
	.border.active::after {
		opacity: 1;
	}

	.resizing,
	.resizing .cells {
		cursor: col-resize;
	}

	.shares {
		position: absolute;
		inset-block-start: var(--studio-gap-3);
		inset-inline-start: 50%;
		z-index: 1;
		padding: 0.0625rem var(--studio-gap-3);
		border-radius: var(--studio-radius);
		background-color: var(--studio-accent);
		color: var(--studio-on-accent);
		font-size: var(--studio-font-size-xs);
		font-variant-numeric: tabular-nums;
		line-height: 1.4;
		white-space: nowrap;
		translate: -50%;
	}

	.clip {
		position: absolute;
		inset: -1px;
		overflow: clip;
	}

	.highlight {
		position: absolute;
		margin: 1px;
		box-shadow: inset 0 0 0 2px var(--studio-accent);
	}

	.highlight.range {
		background-color: color-mix(in oklch, var(--studio-accent) 10%, transparent);
	}
</style>
