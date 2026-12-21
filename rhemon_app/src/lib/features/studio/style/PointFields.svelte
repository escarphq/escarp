<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Point } from '../canvas/geometry.ts';
	import FieldRow from '../ui/FieldRow.svelte';
	import NumberField from '../ui/NumberField.svelte';

	interface Props {
		label: string;
		x: number;
		y: number;
		onpreview: (point: Point) => void;
		oncancel: () => void;
		oncommit: (point: Point) => void;
	}

	const PERCENT = 100;

	let { label, x, y, onpreview, oncancel, oncommit }: Props = $props();

	const axes = $derived([
		{ name: 'X', value: x, move: (value: number): Point => ({ x: value / PERCENT, y }) },
		{ name: 'Y', value: y, move: (value: number): Point => ({ x, y: value / PERCENT }) }
	]);
</script>

<FieldRow {label} columns={2}>
	{#each axes as { name, value, move } (name)}
		<NumberField
			label="{label} {name}"
			prefix={name}
			value={value * PERCENT}
			unit="%"
			precision={1}
			min={0}
			max={PERCENT}
			onpreview={(next: number) => onpreview(move(next))}
			{oncancel}
			oncommit={(next: number) => oncommit(move(next))}
		/>
	{/each}
</FieldRow>
