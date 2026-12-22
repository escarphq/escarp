<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import {
		DEFAULT_TABLE_LINES,
		MAX_TABLE_LINE_WIDTH,
		resolveTableLines
	} from '#lib/features/documents/tables.ts';
	import type { TableLineDisplay, TableLines } from '#lib/features/documents/types.ts';
	import PaintSection from '../inspector/PaintSection.svelte';
	import FieldRow from '../ui/FieldRow.svelte';
	import NumberField from '../ui/NumberField.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import SelectField from '../ui/SelectField.svelte';
	import type { TableEditor } from './table-editor.svelte.ts';
	import { omitFields } from './table-model.ts';
	import { DEFAULT_RULE } from '../style/default-colors.ts';

	interface Props {
		table: TableEditor;
	}

	const DEFAULT_WIDTH = 1;
	const MIN_WIDTH = 0.5;
	const DEFAULT_COLOR = DEFAULT_RULE;
	const LINE_KEY = 'lines';

	const DISPLAYS: readonly { value: TableLineDisplay; label: string }[] = [
		{ value: 'rows', label: m.studio_table_lines_rows() },
		{ value: 'all', label: m.studio_table_lines_all() },
		{ value: 'outline', label: m.studio_table_lines_outline() },
		{ value: 'none', label: m.studio_table_lines_none() }
	];

	let { table }: Props = $props();

	const lines = $derived(resolveTableLines(table.node?.lines));
	const colors = $derived(new Map([[LINE_KEY, lines.color]]));

	function withLines(change: Partial<TableLines>): TableLines {
		return { ...table.node?.lines, show: lines.show, ...change };
	}

	function setLines(change: Partial<TableLines>) {
		const next = withLines(change);
		const unset = Object.keys(next).filter((field) => next[field] === undefined);
		const kept = omitFields(next, unset) as TableLines;
		const isDefault = Object.keys(kept).length === 1 && kept.show === DEFAULT_TABLE_LINES;
		table.setLines(isDefault ? undefined : kept);
	}
</script>

<PanelSection title={m.studio_table_lines()}>
	<SelectField
		label={m.studio_table_lines_show()}
		options={DISPLAYS}
		value={lines.show}
		onchange={(show: TableLineDisplay) => setLines({ show })}
	/>
	{#if lines.show !== 'none'}
		<FieldRow label={m.studio_table_line_width()}>
			<NumberField
				label={m.studio_table_line_width()}
				prefix="W"
				value={lines.width ?? DEFAULT_WIDTH}
				unit="px"
				precision={1}
				min={MIN_WIDTH}
				max={MAX_TABLE_LINE_WIDTH}
				oncommit={(width: number) =>
					setLines({ width: width === DEFAULT_WIDTH ? undefined : width })}
			/>
		</FieldRow>
	{/if}
</PanelSection>
{#if lines.show !== 'none'}
	<PaintSection
		title={m.studio_table_line_color()}
		paints={colors}
		removable
		initial={DEFAULT_COLOR}
		onpreview={(paints: Map<string, string>) =>
			table.previewLines(withLines({ color: paints.get(LINE_KEY) }))}
		oncancel={() => table.cancelPreview()}
		oncommit={(paints: Map<string, string | undefined>) =>
			setLines({ color: paints.get(LINE_KEY) })}
	/>
{/if}
