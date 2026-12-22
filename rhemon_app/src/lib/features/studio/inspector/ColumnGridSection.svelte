<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import Columns3 from '@lucide/svelte/icons/columns-3';
	import MoveHorizontal from '@lucide/svelte/icons/move-horizontal';
	import Minus from '@lucide/svelte/icons/minus';
	import SquareDashed from '@lucide/svelte/icons/square-dashed';
	import Plus from '@lucide/svelte/icons/plus';
	import {
		AUTO_LAYOUT_SPACING_MAX,
		resolveColumnGrid,
		resolveLayout,
		type ResolvedColumnGrid
	} from '#lib/features/documents/layout.ts';
	import { MAX_COLUMN_GRID_COUNT, MIN_COLUMN_GRID_COUNT } from '#lib/features/documents/limits.ts';
	import type { NodeId } from '#lib/features/documents/types.ts';
	import { changeColumnGrid, listColumns, suggestColumnGrid } from '../canvas/column-grid.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import IconButton from '../ui/IconButton.svelte';
	import NumberField from '../ui/NumberField.svelte';
	import PanelSection from '../ui/PanelSection.svelte';

	interface Props {
		id: NodeId;
	}

	let { id }: Props = $props();

	const { editor } = getStudioSession();

	const container = $derived(editor.document.nodes[id]);
	const layout = $derived(resolveLayout(container, editor.breakpoint));
	const own = $derived(layout?.source === editor.breakpoint && !editor.readerPreview);
	const grid = $derived(resolveColumnGrid(container, editor.breakpoint));
	const fits = $derived(!grid || !layout || listColumns(grid, layout.width).length > 0);

	function transaction(next: ResolvedColumnGrid | undefined) {
		return {
			label: m.studio_history_column_grid(),
			operations: changeColumnGrid(editor.store.committedDocument, id, editor.breakpoint, next)
		};
	}

	function commit(next: ResolvedColumnGrid | undefined) {
		editor.store.commit(transaction(next));
	}

	function preview(change: Partial<ResolvedColumnGrid>) {
		if (grid) editor.store.preview(transaction({ ...grid, ...change }));
	}

	function change(update: Partial<ResolvedColumnGrid>) {
		if (grid) commit({ ...grid, ...update });
	}
</script>

{#snippet toggle()}
	<IconButton
		icon={grid ? Minus : Plus}
		label={grid ? m.studio_column_grid_remove() : m.studio_column_grid_add()}
		size="sm"
		onclick={() => commit(grid ? undefined : layout && suggestColumnGrid(layout.width))}
	/>
{/snippet}

{#if own && layout}
	<PanelSection title={m.studio_column_grid()} actions={toggle}>
		{#if grid}
			<NumberField
				label={m.studio_column_grid_count()}
				icon={Columns3}
				value={grid.count}
				min={MIN_COLUMN_GRID_COUNT}
				max={MAX_COLUMN_GRID_COUNT}
				step={1}
				precision={0}
				onpreview={(count: number) => preview({ count })}
				oncancel={() => editor.store.cancelPreview()}
				oncommit={(count: number) => change({ count })}
			/>
			<div class="pair">
				<NumberField
					label={m.studio_column_grid_gutter()}
					icon={MoveHorizontal}
					value={grid.gutter}
					unit="px"
					min={0}
					max={AUTO_LAYOUT_SPACING_MAX}
					onpreview={(gutter: number) => preview({ gutter })}
					oncancel={() => editor.store.cancelPreview()}
					oncommit={(gutter: number) => change({ gutter })}
				/>
				<NumberField
					label={m.studio_column_grid_margin()}
					icon={SquareDashed}
					value={grid.margin}
					unit="px"
					min={0}
					max={AUTO_LAYOUT_SPACING_MAX}
					onpreview={(margin: number) => preview({ margin })}
					oncancel={() => editor.store.cancelPreview()}
					oncommit={(margin: number) => change({ margin })}
				/>
			</div>
			<p class="note">
				{fits ? m.studio_column_grid_note() : m.studio_column_grid_no_room()}
			</p>
		{/if}
	</PanelSection>
{/if}

<style>
	.pair {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr)) var(--studio-field-height);
		gap: var(--studio-gap-3);
	}

	.note {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>
