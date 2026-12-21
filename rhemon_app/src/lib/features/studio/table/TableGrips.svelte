<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import Plus from '@lucide/svelte/icons/plus';
	import type { TableEditor } from './table-editor.svelte.ts';
	import { edgesOf, type TableGeometry } from './table-geometry.ts';
	import type { TableAxis } from './table-model.ts';

	interface Props {
		table: TableEditor;
		geometry: TableGeometry;
		viewportHeight: number;
		dropLine: { axis: TableAxis; index: number } | undefined;
		onlinedown: (event: PointerEvent, axis: TableAxis, index: number) => void;
		onlinemenu: (event: MouseEvent, axis: TableAxis, index: number) => void;
	}

	const AXES: readonly TableAxis[] = ['column', 'row'];

	let { table, geometry, viewportHeight, dropLine, onlinedown, onlinemenu }: Props = $props();

	function listLines(axis: TableAxis) {
		const edges = edgesOf(geometry, axis);
		const { start, count } = table.linesOf(axis);
		const offset = geometry.origin.y;
		return edges
			.slice(1)
			.map((edge, index) => ({
				index,
				start: Math.min(edges[index], edge),
				size: Math.abs(edge - edges[index]),
				active: table.range !== undefined && index >= start && index < start + count,
				selected: table.coversLines(axis) && index >= start && index < start + count
			}))
			.filter(
				(line) =>
					axis === 'column' ||
					geometry.rotation !== 0 ||
					(offset + line.start + line.size >= 0 && offset + line.start <= viewportHeight)
			);
	}

	function labelLine(axis: TableAxis, index: number): string {
		return axis === 'row'
			? m.studio_table_select_row({ number: index + 1 })
			: m.studio_table_select_column({ number: index + 1 });
	}

	const dropPosition = $derived(dropLine && edgesOf(geometry, dropLine.axis)[dropLine.index]);
	const top = $derived(geometry.rows[0]);
	const height = $derived((geometry.rows.at(-1) ?? top) - top);
</script>

{#each AXES as axis (axis)}
	<div class={['grips', axis]}>
		{#each listLines(axis) as line (line.index)}
			<button
				type="button"
				class={['grip', { active: line.active, selected: line.selected }]}
				tabindex="-1"
				aria-label={labelLine(axis, line.index)}
				aria-pressed={line.selected}
				style:left={axis === 'column' ? `${line.start}px` : undefined}
				style:inline-size={axis === 'column' ? `${line.size}px` : undefined}
				style:top={axis === 'row' ? `${line.start}px` : undefined}
				style:block-size={axis === 'row' ? `${line.size}px` : undefined}
				onpointerdown={(event) => onlinedown(event, axis, line.index)}
				oncontextmenu={(event) => onlinemenu(event, axis, line.index)}
			></button>
		{/each}
	</div>
{/each}

{#if !table.lineLimitReached('row')}
	<button
		type="button"
		class="add below"
		tabindex="-1"
		aria-label={m.studio_table_add_row()}
		onpointerdown={(event) => event.preventDefault()}
		onclick={() => table.insertAt('row', table.countLines('row'))}
	>
		<Plus class="studio-icon" aria-hidden="true" />
	</button>
{/if}
{#if !table.lineLimitReached('column')}
	<button
		type="button"
		class="add beside"
		tabindex="-1"
		aria-label={m.studio_table_add_column()}
		style:top="{top}px"
		style:block-size="{height}px"
		onpointerdown={(event) => event.preventDefault()}
		onclick={() => table.insertAt('column', table.countLines('column'))}
	>
		<Plus class="studio-icon" aria-hidden="true" />
	</button>
{/if}

{#if dropLine && dropPosition !== undefined}
	<div
		class={['drop-line', dropLine.axis]}
		style:left={dropLine.axis === 'column' ? `${dropPosition}px` : undefined}
		style:top={dropLine.axis === 'row' ? `${dropPosition}px` : `${top}px`}
		style:block-size={dropLine.axis === 'column' ? `${height}px` : undefined}
	></div>
{/if}

<style>
	.grips {
		--grip-size: 0.625rem;
		--grip-gap: 0.25rem;

		position: absolute;
	}

	.grips.column {
		inset-inline: 0;
		inset-block-start: calc(-1 * (var(--grip-size) + var(--grip-gap)));
		block-size: var(--grip-size);
		overflow: clip;
	}

	.grips.row {
		inset-block: 0;
		inset-inline-start: calc(-1 * (var(--grip-size) + var(--grip-gap)));
		inline-size: var(--grip-size);
	}

	.grip {
		position: absolute;
		inline-size: 100%;
		block-size: 100%;
		padding: 0;
		cursor: grab;
		pointer-events: auto;
		touch-action: none;
	}

	.grip::before {
		content: '';
		position: absolute;
		inset: 1px;
		border-radius: calc(var(--studio-radius) / 2);
		background-color: color-mix(in oklab, var(--studio-text-subtle) 45%, var(--studio-raised));
		transition: background-color var(--studio-duration) linear;
	}

	.grip.active::before {
		background-color: color-mix(in oklab, var(--studio-accent) 45%, var(--studio-raised));
	}

	.grip:hover::before,
	.grip.selected::before {
		background-color: var(--studio-accent);
	}

	.add {
		position: absolute;
		display: grid;
		place-items: center;
		border-radius: var(--studio-radius);
		background-color: color-mix(in oklab, var(--studio-text-subtle) 15%, var(--studio-raised));
		color: var(--studio-text-muted);
		pointer-events: auto;
		transition: background-color var(--studio-duration) linear;
	}

	.add:hover {
		background-color: var(--studio-accent);
		color: var(--studio-on-accent);
	}

	.add :global(.studio-icon) {
		inline-size: var(--studio-icon-size-xs);
		block-size: var(--studio-icon-size-xs);
	}

	.add.below {
		inset-inline: 0;
		inset-block-start: calc(100% + var(--studio-gap-2));
		block-size: var(--studio-icon-size-sm);
	}

	.add.beside {
		inset-inline-start: calc(100% + var(--studio-gap-2));
		inline-size: var(--studio-icon-size-sm);
	}

	.drop-line {
		position: absolute;
		background-color: var(--studio-accent);
	}

	.drop-line.row {
		inset-inline: 0;
		block-size: 3px;
		translate: 0 -50%;
	}

	.drop-line.column {
		inline-size: 3px;
		translate: -50%;
	}
</style>
