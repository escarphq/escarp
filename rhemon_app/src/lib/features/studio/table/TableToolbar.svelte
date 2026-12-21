<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import Bold from '@lucide/svelte/icons/bold';
	import Columns3 from '@lucide/svelte/icons/columns-3';
	import Italic from '@lucide/svelte/icons/italic';
	import PaintBucket from '@lucide/svelte/icons/paint-bucket';
	import PanelLeft from '@lucide/svelte/icons/panel-left';
	import PanelTop from '@lucide/svelte/icons/panel-top';
	import Rows3 from '@lucide/svelte/icons/rows-3';
	import TableCellsMerge from '@lucide/svelte/icons/table-cells-merge';
	import TableCellsSplit from '@lucide/svelte/icons/table-cells-split';
	import TextAlignStart from '@lucide/svelte/icons/text-align-start';
	import FormatBar from '../text/FormatBar.svelte';
	import IconButton from '../ui/IconButton.svelte';
	import type { StudioIcon } from '../ui/icon.ts';
	import { separator, type MenuEntry } from '../ui/menu.ts';
	import { CELL_ALIGNS, CELL_VERTICAL_ALIGNS } from './alignment.ts';
	import FillSwatches from './FillSwatches.svelte';
	import type { TableEditor } from './table-editor.svelte.ts';
	import { listLineEntries } from './table-menu.ts';
	import type { TableAxis } from './table-model.ts';
	import TableMenu from './TableMenu.svelte';

	interface Props {
		table: TableEditor;
		apple: boolean;
		returnFocus: () => void;
	}

	type ToolbarMenu = 'row' | 'column' | 'align';

	const MENU_GAP = 4;
	const MENUS: readonly { id: ToolbarMenu; label: string; icon: StudioIcon }[] = [
		{ id: 'row', label: m.studio_table_rows(), icon: Rows3 },
		{ id: 'column', label: m.studio_table_columns(), icon: Columns3 },
		{ id: 'align', label: m.studio_table_alignment(), icon: TextAlignStart }
	];
	const HEADERS: readonly { axis: TableAxis; label: string; icon: StudioIcon }[] = [
		{ axis: 'row', label: m.studio_table_header_row(), icon: PanelTop },
		{ axis: 'column', label: m.studio_table_header_column(), icon: PanelLeft }
	];

	let { table, apple, returnFocus }: Props = $props();

	let element: HTMLElement | undefined = $state();
	let menu = $state.raw<
		{ id: ToolbarMenu; label: string; x: number; y: number; focusFirst: boolean } | undefined
	>();
	let fillOpen = $state(false);

	const headerCounts = $derived({
		row: table.grid?.headerRows ?? 0,
		column: table.grid?.headerColumns ?? 0
	});
	const fillTriggerId = $props.id();

	function listAlignEntries(): MenuEntry[] {
		const { cells } = table;
		return [
			...CELL_ALIGNS.map(({ value, label, icon }) => ({
				kind: 'action' as const,
				id: value,
				label,
				icon,
				checked: cells.every(({ cell }) => cell.align === value),
				run: () => table.format({ align: value })
			})),
			separator('align'),
			...CELL_VERTICAL_ALIGNS.map(({ value, label, icon }) => ({
				kind: 'action' as const,
				id: value,
				label,
				icon,
				checked: cells.every(({ cell }) => (cell.valign ?? 'top') === value),
				run: () => table.format({ valign: value === 'top' ? undefined : value })
			}))
		];
	}

	const entries = $derived.by(() => {
		if (!menu) return [];
		return menu.id === 'align' ? listAlignEntries() : listLineEntries(table, menu.id);
	});

	function toggleMenu(event: MouseEvent, id: ToolbarMenu, label: string) {
		if (menu?.id === id) {
			closeMenu();
			return;
		}
		if (!(event.currentTarget instanceof Element)) return;
		const { left, bottom } = event.currentTarget.getBoundingClientRect();
		menu = { id, label, x: left, y: bottom + MENU_GAP, focusFirst: event.detail === 0 };
	}

	function closeMenu() {
		menu = undefined;
		returnFocus();
	}

	function closeFillOutside({ target }: PointerEvent) {
		if (fillOpen && !(target instanceof Node && element?.contains(target))) fillOpen = false;
	}

	function closeFill(event: KeyboardEvent) {
		if (event.key !== 'Escape' || !fillOpen) return;
		event.preventDefault();
		event.stopPropagation();
		fillOpen = false;
		returnFocus();
	}

	function modKey(key: string): string {
		return apple ? `⌘${key}` : `${m.studio_key_ctrl()}+${key}`;
	}
</script>

<svelte:window onpointerdowncapture={closeFillOutside} />

<div class="bars" bind:this={element} data-table-editor>
	{#if table.textEditor}
		<FormatBar textEditor={table.textEditor} {apple} onfocusout={() => undefined} />
	{/if}
	{#if table.textEditor?.linkDraft === undefined}
		<div
			class="toolbar"
			role="toolbar"
			aria-label={m.studio_table_toolbar()}
			tabindex="-1"
			onmousedown={(event) => event.preventDefault()}
			onkeydown={closeFill}
		>
			{#if !table.textEditor}
				<IconButton
					label={m.studio_format_bold()}
					icon={Bold}
					size="sm"
					placement="top"
					shortcut={modKey('B')}
					onclick={() => table.toggleMark('strong')}
				/>
				<IconButton
					label={m.studio_format_italic()}
					icon={Italic}
					size="sm"
					placement="top"
					shortcut={modKey('I')}
					onclick={() => table.toggleMark('emphasis')}
				/>
				<span class="divider" aria-hidden="true"></span>
			{/if}
			{#each MENUS as { id, label, icon } (id)}
				<IconButton
					{label}
					{icon}
					size="sm"
					placement="top"
					active={menu?.id === id}
					aria-haspopup="menu"
					aria-expanded={menu?.id === id}
					onclick={(event: MouseEvent) => toggleMenu(event, id, label)}
				/>
			{/each}
			<span class="fill-anchor">
				<IconButton
					id={fillTriggerId}
					label={m.studio_table_fill()}
					icon={PaintBucket}
					size="sm"
					placement="top"
					active={fillOpen}
					aria-expanded={fillOpen}
					onclick={() => (fillOpen = !fillOpen)}
				/>
				{#if fillOpen}
					<div class="fill">
						<FillSwatches
							{table}
							onpick={() => {
								fillOpen = false;
								returnFocus();
							}}
						/>
					</div>
				{/if}
			</span>
			<span class="divider" aria-hidden="true"></span>
			<IconButton
				label={m.studio_table_merge()}
				icon={TableCellsMerge}
				size="sm"
				placement="top"
				disabled={table.mergeBlocker !== undefined}
				reason={table.mergeBlocker}
				onclick={() => table.merge()}
			/>
			<IconButton
				label={m.studio_table_split()}
				icon={TableCellsSplit}
				size="sm"
				placement="top"
				disabled={!table.canSplit}
				reason={m.studio_table_split_reason()}
				onclick={() => table.split()}
			/>
			<span class="divider" aria-hidden="true"></span>
			{#each HEADERS as { axis, label, icon } (axis)}
				<IconButton
					{label}
					{icon}
					size="sm"
					placement="top"
					pressed={headerCounts[axis] > 0}
					active={headerCounts[axis] > 0}
					onclick={() => table.setHeader(axis, headerCounts[axis] > 0 ? 0 : 1)}
				/>
			{/each}
		</div>
	{/if}
</div>

{#if menu}
	{#key menu.id}
		<TableMenu
			{entries}
			label={menu.label}
			x={menu.x}
			y={menu.y}
			focusFirst={menu.focusFirst}
			onclose={closeMenu}
		/>
	{/key}
{/if}

<style>
	.bars {
		display: flex;
		gap: var(--studio-gap-3);
	}

	.toolbar {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-1);
		padding: var(--studio-gap-2);
		border-radius: var(--studio-radius-lg);
		background-color: var(--studio-panel);
		box-shadow:
			0 0 0 1px var(--studio-border),
			var(--studio-shadow-menu);
	}

	.divider {
		inline-size: 1px;
		block-size: var(--studio-control-height-sm);
		margin-inline: var(--studio-gap-2);
		background-color: var(--studio-border);
	}

	.fill-anchor {
		position: relative;
		display: grid;
	}

	.fill {
		position: absolute;
		inset-block-start: calc(100% + var(--studio-gap-3));
		inset-inline-start: 0;
		z-index: var(--studio-layer-menu);
		inline-size: max-content;
		max-inline-size: 10rem;
		padding: var(--studio-gap-4);
		border-radius: var(--studio-radius-lg);
		background-color: var(--studio-raised);
		box-shadow: var(--studio-shadow-menu);
	}
</style>
