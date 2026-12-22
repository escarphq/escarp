<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ArrowDown from '@lucide/svelte/icons/arrow-down';
	import ArrowLeft from '@lucide/svelte/icons/arrow-left';
	import ArrowRight from '@lucide/svelte/icons/arrow-right';
	import ArrowUp from '@lucide/svelte/icons/arrow-up';
	import Plus from '@lucide/svelte/icons/plus';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import { tick } from 'svelte';
	import {
		MAX_CHART_CATEGORIES,
		MAX_CHART_LABEL_LENGTH,
		MAX_CHART_SERIES
	} from '#lib/features/documents/limits.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import IconButton from '../ui/IconButton.svelte';
	import {
		insertCategory,
		insertSeries,
		moveCategory,
		moveSeries,
		removeCategory,
		removeSeries,
		setCategory,
		setSeriesName,
		setValue,
		type ChartData
	} from './chart-data.ts';
	import { formatChartInput, getDecimalSeparator, parseChartNumber } from './number-input.ts';
	import {
		CATEGORY_COLUMN,
		HEADER_ROW,
		pasteTable,
		type CellPosition,
		type PasteResult
	} from './paste.ts';
	import { readTextTable } from './tabular-text.ts';

	interface Props {
		data: ChartData;
		height: string;
		onchange: (data: ChartData, label: string) => void;
		onundo?: () => void;
		onredo?: () => void;
	}

	let { data, height, onchange, onundo, onredo }: Props = $props();

	const OVERSCAN = 6;
	const INITIAL_ROW_HEIGHT = 26;
	const DECIMAL = getDecimalSeparator(getLocale());

	let active = $state.raw<CellPosition>({ row: 0, column: CATEGORY_COLUMN });
	let draft = $state<string | undefined>();
	let notice = $state('');
	let scroller: HTMLDivElement | undefined = $state();
	let scrollTop = $state(0);
	let viewportHeight = $state(0);
	let rowHeight = $state(INITIAL_ROW_HEIGHT);
	let keepsSelectionOnRelease = false;

	const rowCount = $derived(data.categories.length);
	const seriesCount = $derived(data.series.length);
	const shownRows = $derived(Math.min(rowCount + 1, MAX_CHART_CATEGORIES));
	const shownColumns = $derived(Math.max(seriesCount, 1));
	const cell = $derived(clampCell(active));
	const onRow = $derived(cell.row >= 0 && cell.row < rowCount);
	const onSeries = $derived(cell.column >= 0 && cell.column < seriesCount);
	const columns = $derived(Array.from({ length: shownColumns }, (_, column) => column));
	const rows = $derived.by(() => {
		const first = Math.max(Math.floor(scrollTop / rowHeight) - OVERSCAN, 0);
		const last = Math.min(
			Math.ceil((scrollTop + viewportHeight) / rowHeight) + OVERSCAN,
			shownRows
		);
		const visible = Array.from({ length: Math.max(last - first, 0) }, (_, index) => first + index);
		if (cell.row < 0 || visible.includes(cell.row)) return visible;
		return cell.row < first ? [cell.row, ...visible] : [...visible, cell.row];
	});

	function clampCell({ row, column }: CellPosition): CellPosition {
		const lastColumn = shownColumns - 1;
		const clamped = Math.min(Math.max(column, CATEGORY_COLUMN), lastColumn);
		if (row <= HEADER_ROW) return { row: HEADER_ROW, column: Math.max(clamped, 0) };
		return { row: Math.min(row, shownRows - 1), column: clamped };
	}

	function readCell({ row, column }: CellPosition): string {
		if (row === HEADER_ROW) return data.series[column]?.name ?? '';
		if (column === CATEGORY_COLUMN) return data.categories[row] ?? '';
		return formatChartInput(data.series[column]?.values[row] ?? null, DECIMAL);
	}

	function nameRow(row: number): string {
		return data.categories[row] || m.studio_chart_row_name({ number: row + 1 });
	}

	function nameSeries(column: number): string {
		return data.series[column]?.name || m.studio_chart_series_name({ number: column + 1 });
	}

	function labelCell({ row, column }: CellPosition): string {
		if (row === HEADER_ROW) return m.studio_chart_series_label({ number: column + 1 });
		if (column === CATEGORY_COLUMN) return m.studio_chart_category_label({ number: row + 1 });
		return m.studio_chart_value_label({ category: nameRow(row), series: nameSeries(column) });
	}

	function suggestCell({ row, column }: CellPosition): string {
		if (row === HEADER_ROW) return m.studio_chart_series_name({ number: column + 1 });
		if (column >= 0) return row < rowCount ? '–' : '';
		return row < rowCount
			? m.studio_chart_row_name({ number: row + 1 })
			: m.studio_chart_add_category();
	}

	function changeCell(text: string): ChartData | undefined {
		if (cell.row === HEADER_ROW) return setSeriesName(data, cell.column, text);
		if (cell.column === CATEGORY_COLUMN) return setCategory(data, cell.row, text);
		const parsed = parseChartNumber(text, DECIMAL);
		if (parsed.kind === 'value') return setValue(data, cell.row, cell.column, parsed.value);
		notice = m.studio_chart_invalid_value({ text: text.trim() });
		return undefined;
	}

	function commitDraft() {
		if (draft === undefined) return;
		const text = draft;
		draft = undefined;
		notice = '';
		if (text === readCell(cell)) return;
		const changed = changeCell(text);
		if (changed) onchange(changed, m.studio_history_chart_data());
	}

	async function focusCell(position: CellPosition) {
		commitDraft();
		active = clampCell(position);
		await tick();
		const input = scroller?.querySelector<HTMLInputElement>('[data-active]');
		input?.focus();
		input?.select();
	}

	function changeStructure(changed: ChartData, position: CellPosition) {
		notice = '';
		onchange(changed, m.studio_history_chart_data());
		active = position;
	}

	function addRow() {
		commitDraft();
		if (rowCount >= MAX_CHART_CATEGORIES) return;
		const row = onRow ? cell.row + 1 : rowCount;
		changeStructure(insertCategory(data, row), { row, column: CATEGORY_COLUMN });
		void focusCell(active);
	}

	function addSeries() {
		commitDraft();
		if (seriesCount >= MAX_CHART_SERIES) return;
		const column = onSeries ? cell.column + 1 : seriesCount;
		changeStructure(insertSeries(data, column), { row: HEADER_ROW, column });
		void focusCell(active);
	}

	function moveRow(offset: number): boolean {
		commitDraft();
		const row = cell.row + offset;
		if (!onRow || row < 0 || row >= rowCount) return false;
		changeStructure(moveCategory(data, cell.row, row), { ...cell, row });
		return true;
	}

	function shiftSeries(offset: number): boolean {
		commitDraft();
		const column = cell.column + offset;
		if (!onSeries || column < 0 || column >= seriesCount) return false;
		changeStructure(moveSeries(data, cell.column, column), { ...cell, column });
		return true;
	}

	function reorder(event: KeyboardEvent): boolean {
		if (event.key === 'ArrowUp') return moveRow(-1);
		if (event.key === 'ArrowDown') return moveRow(1);
		if (event.key === 'ArrowLeft') return shiftSeries(-1);
		return event.key === 'ArrowRight' && shiftSeries(1);
	}

	function findNeighbor(event: KeyboardEvent & { currentTarget: HTMLInputElement }) {
		const { selectionStart, selectionEnd, value } = event.currentTarget;
		const whole = draft === undefined && selectionStart === 0 && selectionEnd === value.length;
		const collapsed = selectionStart === selectionEnd;
		const { row, column } = cell;
		switch (event.key) {
			case 'Enter':
				return { row: row + (event.shiftKey ? -1 : 1), column };
			case 'ArrowUp':
				return { row: row - 1, column };
			case 'ArrowDown':
				return { row: row + 1, column };
			case 'ArrowLeft':
				return whole || (collapsed && selectionStart === 0)
					? { row, column: column - 1 }
					: undefined;
			case 'ArrowRight':
				return whole || (collapsed && selectionEnd === value.length)
					? { row, column: column + 1 }
					: undefined;
			default:
				return undefined;
		}
	}

	function findHistoryStep(event: KeyboardEvent): (() => void) | undefined {
		if (!(event.ctrlKey || event.metaKey) || event.altKey || draft !== undefined) return undefined;
		const key = event.key.toLowerCase();
		if (key === 'z') return event.shiftKey ? onredo : onundo;
		return key === 'y' ? onredo : undefined;
	}

	function handleKeydown(event: KeyboardEvent & { currentTarget: HTMLInputElement }) {
		if (event.isComposing) return;
		const historyStep = findHistoryStep(event);
		if (historyStep) {
			event.preventDefault();
			historyStep();
			return;
		}
		if (event.key === 'Escape' && draft !== undefined) {
			event.preventDefault();
			event.stopPropagation();
			draft = undefined;
			return;
		}
		if (event.ctrlKey || event.metaKey) return;
		if (event.altKey) {
			if (!event.key.startsWith('Arrow')) return;
			event.preventDefault();
			if (reorder(event)) void focusCell(active);
			return;
		}
		if (event.shiftKey && event.key !== 'Enter') return;
		const neighbor = findNeighbor(event);
		if (!neighbor) return;
		event.preventDefault();
		void focusCell(neighbor);
	}

	function describePaste({ values, unreadable, cutRows, cutSeries }: PasteResult): string {
		return [
			m.studio_chart_pasted({ count: values }),
			unreadable > 0 ? m.studio_chart_pasted_unreadable({ count: unreadable }) : '',
			cutRows > 0 ? m.studio_chart_pasted_cut_rows({ limit: MAX_CHART_CATEGORIES }) : '',
			cutSeries > 0 ? m.studio_chart_pasted_cut_series({ limit: MAX_CHART_SERIES }) : ''
		]
			.filter(Boolean)
			.join(' ');
	}

	function handlePaste(event: ClipboardEvent) {
		const table = readTextTable(event.clipboardData?.getData('text/plain') ?? '');
		if (table.length === 0 || (table.length === 1 && table[0].length === 1)) return;
		event.preventDefault();
		draft = undefined;
		const result = pasteTable(data, table, cell, DECIMAL);
		onchange(result.data, m.studio_history_chart_paste());
		notice = describePaste(result);
	}
</script>

{#snippet cellInput(position: CellPosition)}
	{@const current = position.row === cell.row && position.column === cell.column}
	<input
		type="text"
		class={{ number: position.row >= 0 && position.column >= 0 }}
		aria-label={labelCell(position)}
		placeholder={suggestCell(position)}
		autocomplete="off"
		spellcheck="false"
		inputmode={position.row >= 0 && position.column >= 0 ? 'decimal' : undefined}
		maxlength={MAX_CHART_LABEL_LENGTH}
		tabindex={position.row === cell.row ? 0 : -1}
		data-active={current || undefined}
		value={current && draft !== undefined ? draft : readCell(position)}
		oninput={(event) => (draft = event.currentTarget.value)}
		onpointerdown={(event) => {
			keepsSelectionOnRelease = document.activeElement !== event.currentTarget;
		}}
		onmouseup={(event) => {
			if (keepsSelectionOnRelease) event.preventDefault();
			keepsSelectionOnRelease = false;
		}}
		onfocus={(event) => {
			active = position;
			event.currentTarget.select();
		}}
		onblur={commitDraft}
		onkeydown={handleKeydown}
	/>
{/snippet}

<div class="editor" style:--column-count={shownColumns}>
	<div class="toolbar">
		<div class="tools" role="group" aria-label={m.studio_chart_row_tools()}>
			<span class="tools-label" aria-hidden="true">{m.studio_chart_row_tools()}</span>
			<IconButton
				icon={Plus}
				label={m.studio_chart_row_add()}
				size="sm"
				disabled={rowCount >= MAX_CHART_CATEGORIES}
				reason={m.studio_chart_row_limit({ limit: MAX_CHART_CATEGORIES })}
				onclick={addRow}
			/>
			<IconButton
				icon={ArrowUp}
				label={m.studio_chart_row_up()}
				size="sm"
				disabled={!onRow || cell.row === 0}
				onclick={() => moveRow(-1)}
			/>
			<IconButton
				icon={ArrowDown}
				label={m.studio_chart_row_down()}
				size="sm"
				disabled={!onRow || cell.row === rowCount - 1}
				onclick={() => moveRow(1)}
			/>
			<IconButton
				icon={Trash2}
				label={m.studio_chart_row_remove()}
				size="sm"
				disabled={!onRow}
				onclick={() => changeStructure(removeCategory(data, cell.row), cell)}
			/>
		</div>
		<div class="tools" role="group" aria-label={m.studio_chart_series_tools()}>
			<span class="tools-label" aria-hidden="true">{m.studio_chart_series_tools()}</span>
			<IconButton
				icon={Plus}
				label={m.studio_chart_series_add()}
				size="sm"
				disabled={seriesCount >= MAX_CHART_SERIES}
				reason={m.studio_chart_series_limit({ limit: MAX_CHART_SERIES })}
				onclick={addSeries}
			/>
			<IconButton
				icon={ArrowLeft}
				label={m.studio_chart_series_left()}
				size="sm"
				disabled={!onSeries || cell.column === 0}
				onclick={() => shiftSeries(-1)}
			/>
			<IconButton
				icon={ArrowRight}
				label={m.studio_chart_series_right()}
				size="sm"
				disabled={!onSeries || cell.column === seriesCount - 1}
				onclick={() => shiftSeries(1)}
			/>
			<IconButton
				icon={Trash2}
				label={m.studio_chart_series_remove()}
				size="sm"
				disabled={!onSeries}
				onclick={() => changeStructure(removeSeries(data, cell.column), cell)}
			/>
		</div>
	</div>
	<div
		bind:this={scroller}
		bind:clientHeight={viewportHeight}
		class="grid"
		role="grid"
		tabindex="-1"
		aria-label={m.studio_chart_data()}
		aria-rowcount={shownRows + 1}
		aria-colcount={shownColumns + 1}
		style:--grid-height={height}
		onscroll={(event) => (scrollTop = event.currentTarget.scrollTop)}
		onpaste={handlePaste}
	>
		<div class="row head" role="row" aria-rowindex={1} bind:offsetHeight={rowHeight}>
			<div class="cell label" role="columnheader" aria-colindex={1}>
				<span class="corner">{m.reader_chart_category()}</span>
			</div>
			{#each columns as column (column)}
				<div class="cell" role="columnheader" aria-colindex={column + 2}>
					{@render cellInput({ row: HEADER_ROW, column })}
				</div>
			{/each}
		</div>
		<div class="body" role="rowgroup" style:--row-count={shownRows}>
			{#each rows as row (row)}
				<div
					class={['row', { current: row === cell.row, ghost: row >= rowCount }]}
					role="row"
					aria-rowindex={row + 2}
					style:--row={row}
				>
					<div class="cell label" role="rowheader" aria-colindex={1}>
						{@render cellInput({ row, column: CATEGORY_COLUMN })}
					</div>
					{#each columns as column (column)}
						<div class="cell" role="gridcell" aria-colindex={column + 2}>
							{@render cellInput({ row, column })}
						</div>
					{/each}
				</div>
			{/each}
		</div>
	</div>
	<p class={{ 'visually-hidden': notice === '' }} role="status">{notice}</p>
	<p class="hint">{m.studio_chart_data_hint()}</p>
</div>

<style>
	.editor {
		--row-height: var(--studio-control-height);
		--label-width: 6rem;
		--value-width: 4.5rem;
		--table-width: calc(var(--label-width) + var(--column-count) * var(--value-width));

		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--studio-gap-3);
	}

	.toolbar {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--studio-gap-2) var(--studio-gap-4);
	}

	.tools {
		display: flex;
		align-items: center;
	}

	.tools-label {
		margin-inline-end: var(--studio-gap-1);
		color: var(--studio-text-muted);
		font-size: var(--studio-font-size-sm);
	}

	.grid {
		max-block-size: var(--grid-height);
		overflow: auto;
		border: 1px solid var(--studio-border-strong);
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
		overscroll-behavior: contain;
		scroll-padding: var(--row-height) 0 0 var(--label-width);
		scrollbar-width: thin;
	}

	.row {
		display: grid;
		grid-template-columns: minmax(var(--label-width), 1.4fr) repeat(
				var(--column-count),
				minmax(var(--value-width), 1fr)
			);
		inline-size: 100%;
		min-inline-size: var(--table-width);
		block-size: var(--row-height);
	}

	.head {
		position: sticky;
		inset-block-start: 0;
		z-index: 2;
	}

	.body {
		position: relative;
		min-inline-size: var(--table-width);
		block-size: calc(var(--row-count) * var(--row-height));
	}

	.body .row {
		position: absolute;
		inset-block-start: calc(var(--row) * var(--row-height));
		inset-inline: 0;
	}

	.cell {
		display: flex;
		min-inline-size: 0;
		border-block-end: 1px solid var(--studio-border);
		border-inline-end: 1px solid var(--studio-border);
		background-color: var(--studio-field);
	}

	.label {
		position: sticky;
		inset-inline-start: 0;
		z-index: 1;
	}

	.head .cell,
	.label {
		background-color: var(--studio-raised);
	}

	.current .label {
		background-color: var(--studio-pressed);
	}

	.corner {
		align-self: center;
		padding-inline: var(--studio-gap-3);
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
	}

	input {
		flex: 1;
		min-inline-size: 0;
		padding-inline: var(--studio-gap-3);
		border: 0;
		background: none;
		color: var(--studio-text);
		font-size: var(--studio-font-size);
		outline: none;
		text-overflow: ellipsis;
	}

	.head input {
		font-weight: var(--font-weight-semibold);
		text-align: end;
	}

	.head input::placeholder {
		font-weight: var(--font-weight-regular);
	}

	.number {
		text-align: end;
	}

	input::placeholder {
		color: var(--studio-text-subtle);
	}

	input:hover {
		background-color: var(--studio-field-hover);
	}

	input:focus {
		background-color: var(--studio-panel);
		box-shadow: inset 0 0 0 2px var(--studio-accent);
	}

	[role='status'] {
		color: var(--studio-text);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}

	.hint {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>
