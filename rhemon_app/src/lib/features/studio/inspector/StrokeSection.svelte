<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts" generics="Key">
	import { m } from '#lib/paraglide/messages.js';
	import { MAX_STROKE_WIDTH } from '#lib/features/documents/paths.ts';
	import type { Stroke } from '#lib/features/documents/types.ts';
	import { DEFAULT_STROKE } from '../drawing/path-nodes.ts';
	import NumberField from '../ui/NumberField.svelte';
	import PaintSection from './PaintSection.svelte';

	interface Props {
		strokes: ReadonlyMap<Key, Stroke | undefined>;
		removable?: boolean;
		disabled?: boolean;
		reason?: string;
		onpreview: (strokes: Map<Key, Stroke | undefined>) => void;
		oncancel: () => void;
		oncommit: (strokes: Map<Key, Stroke | undefined>, field: 'color' | 'width') => void;
	}

	const MIN_WIDTH = 0.5;

	let {
		strokes,
		removable = true,
		disabled = false,
		reason,
		onpreview,
		oncancel,
		oncommit
	}: Props = $props();

	const paints = $derived(new Map([...strokes].map(([key, stroke]) => [key, stroke?.color])));
	const width = $derived.by(() => {
		const widths = [...strokes.values()].map((stroke) => stroke?.width);
		return widths.every((value) => value === widths[0]) ? widths[0] : undefined;
	});

	function withColors(colors: ReadonlyMap<Key, string | undefined>) {
		return new Map(
			[...colors].map(([key, color]) => [
				key,
				color === undefined
					? undefined
					: { color, width: strokes.get(key)?.width ?? DEFAULT_STROKE.width }
			])
		);
	}

	function withWidth(value: number) {
		return new Map(
			[...strokes].map(([key, stroke]) => [
				key,
				{ color: stroke?.color ?? DEFAULT_STROKE.color, width: value }
			])
		);
	}
</script>

<PaintSection
	title={m.studio_planned_stroke_title()}
	{paints}
	{removable}
	initial={DEFAULT_STROKE.color}
	{disabled}
	{reason}
	onpreview={(colors: Map<Key, string>) => onpreview(withColors(colors))}
	{oncancel}
	oncommit={(colors: Map<Key, string | undefined>) => oncommit(withColors(colors), 'color')}
>
	<div class="width">
		<NumberField
			label={m.studio_stroke_width()}
			prefix="W"
			value={width}
			mixed={width === undefined}
			unit="px"
			precision={1}
			min={MIN_WIDTH}
			max={MAX_STROKE_WIDTH}
			{disabled}
			{reason}
			oncommit={(value: number) => oncommit(withWidth(value), 'width')}
		/>
	</div>
</PaintSection>

<style>
	.width {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr)) var(--studio-field-height);
		gap: var(--studio-gap-3);
	}
</style>
