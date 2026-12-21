<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import type { NodeId } from '#lib/features/documents/types.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import { DEFAULT_CELL_FILL } from '../table/cell-fills.ts';
	import FillSwatches from '../table/FillSwatches.svelte';
	import { resolveTableEditor } from '../table/session-table-editor.ts';
	import TableCellsSection from '../table/TableCellsSection.svelte';
	import TableLinesSection from '../table/TableLinesSection.svelte';
	import PaintSection from './PaintSection.svelte';

	interface Props {
		id: NodeId;
	}

	let { id }: Props = $props();

	const session = getStudioSession();

	const table = $derived(resolveTableEditor(session, id));
	const fills = $derived(new Map(table.cells.map(({ cell }) => [cell.id, cell.fill])));
</script>

<TableCellsSection {table} />
<PaintSection
	title={m.studio_table_fill()}
	paints={fills}
	removable
	initial={DEFAULT_CELL_FILL}
	onpreview={(paints: Map<string, string>) => table.previewFills(paints)}
	oncancel={() => table.cancelPreview()}
	oncommit={(paints: Map<string, string | undefined>) => table.setFills(paints)}
>
	<FillSwatches {table} />
</PaintSection>
<TableLinesSection {table} />
