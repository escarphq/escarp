<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import type { CellAlign, CellVerticalAlign } from '#lib/features/documents/types.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import FieldRow from '../ui/FieldRow.svelte';
	import NumberField from '../ui/NumberField.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import Segmented from '../ui/Segmented.svelte';
	import { CELL_ALIGNS, CELL_VERTICAL_ALIGNS } from './alignment.ts';
	import type { TableEditor } from './table-editor.svelte.ts';
	import { readColumnShares } from './table-widths.ts';

	interface Props {
		table: TableEditor;
	}

	const FULL_SHARE = 100;

	let { table }: Props = $props();

	const cells = $derived(table.cells.map(({ cell }) => cell));
	const align = $derived(
		cells.every((cell) => cell.align === cells[0].align) ? cells[0]?.align : undefined
	);
	const verticalAlign = $derived(
		cells.every((cell) => cell.valign === cells[0].valign) ? (cells[0]?.valign ?? 'top') : undefined
	);
	const columns = $derived.by(() => {
		if (!table.node) return [];
		const { start, count } = table.linesOf('column');
		return readColumnShares(table.node)
			.map((share, index) => ({ index, share }))
			.slice(start, start + count);
	});
	const title = $derived(
		table.range
			? m.studio_table_selected_cells({ count: cells.length })
			: m.studio_table_all_cells()
	);
</script>

<PanelSection {title}>
	<FieldRow label={m.studio_table_alignment()} columns={2}>
		<Segmented
			label={m.studio_table_align_horizontal()}
			options={CELL_ALIGNS}
			value={align}
			iconOnly
			onchange={(value: CellAlign) => table.format({ align: value })}
		/>
		<Segmented
			label={m.studio_table_align_vertical()}
			options={CELL_VERTICAL_ALIGNS}
			value={verticalAlign}
			iconOnly
			onchange={(value: CellVerticalAlign) =>
				table.format({ valign: value === 'top' ? undefined : value })}
		/>
	</FieldRow>
	<FieldRow label={m.studio_table_column_widths()} columns={2}>
		{#each columns as { index, share } (index)}
			<NumberField
				label={m.studio_table_column_width({ number: index + 1 })}
				prefix={String(index + 1)}
				value={share}
				unit="%"
				min={1}
				max={FULL_SHARE}
				precision={1}
				disabled={table.countLines('column') === 1}
				reason={m.studio_table_single_column()}
				oncommit={(value: number) => table.setShare(index, value)}
			/>
		{/each}
	</FieldRow>
	{#if columns.length > 1}
		<ActionButton onclick={() => table.distribute()}>{m.studio_table_distribute()}</ActionButton>
	{/if}
</PanelSection>
