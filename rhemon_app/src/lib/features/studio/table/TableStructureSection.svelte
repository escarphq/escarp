<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import Columns3 from '@lucide/svelte/icons/columns-3';
	import Rows3 from '@lucide/svelte/icons/rows-3';
	import ActionButton from '../ui/ActionButton.svelte';
	import FieldRow from '../ui/FieldRow.svelte';
	import NumberField from '../ui/NumberField.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import type { TableEditor } from './table-editor.svelte.ts';
	import { LINE_LIMITS } from './table-model.ts';

	interface Props {
		table: TableEditor;
		editing: boolean;
		onedit: () => void;
		onfinish: () => void;
	}

	let { table, editing, onedit, onfinish }: Props = $props();
</script>

<PanelSection title={m.studio_element_table()}>
	<FieldRow label={m.studio_table_size()} columns={2}>
		<NumberField
			label={m.studio_table_rows()}
			icon={Rows3}
			value={table.countLines('row')}
			min={table.countUsedLines('row')}
			max={LINE_LIMITS.row}
			oncommit={(count: number) => table.resize('row', count)}
		/>
		<NumberField
			label={m.studio_table_columns()}
			icon={Columns3}
			value={table.countLines('column')}
			min={table.countUsedLines('column')}
			max={LINE_LIMITS.column}
			oncommit={(count: number) => table.resize('column', count)}
		/>
	</FieldRow>
	<FieldRow label={m.studio_table_headers()} columns={2}>
		<NumberField
			label={m.studio_table_header_rows()}
			icon={Rows3}
			value={table.grid?.headerRows}
			min={0}
			max={table.countLines('row')}
			oncommit={(count: number) => table.setHeader('row', count)}
		/>
		<NumberField
			label={m.studio_table_header_columns()}
			icon={Columns3}
			value={table.grid?.headerColumns}
			min={0}
			max={table.countLines('column')}
			oncommit={(count: number) => table.setHeader('column', count)}
		/>
	</FieldRow>
	<ActionButton onclick={editing ? onfinish : onedit}>
		{editing ? m.studio_table_finish_editing() : m.studio_table_edit_cells()}
	</ActionButton>
</PanelSection>
