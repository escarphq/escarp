<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts" generics="Key">
	import { m } from '#lib/paraglide/messages.js';
	import Blend from '@lucide/svelte/icons/blend';
	import type { Snippet } from 'svelte';
	import NumberField from '../ui/NumberField.svelte';
	import ColorField from './ColorField.svelte';
	import { joinFill, splitFill, type FillParts, type HexInput } from './fill.ts';

	interface Props {
		label: string;
		paints: ReadonlyMap<Key, string | undefined>;
		initial?: string;
		disabled?: boolean;
		reason?: string;
		trailing?: Snippet;
		onpreview: (paints: Map<Key, string>) => void;
		oncancel: () => void;
		oncommit: (paints: Map<Key, string>) => void;
	}

	const FULL_OPACITY = 100;

	let {
		label,
		paints,
		initial = '#000000',
		disabled = false,
		reason,
		trailing,
		onpreview,
		oncancel,
		oncommit
	}: Props = $props();

	const parts = $derived(
		new Map([...paints].map(([key, paint]) => [key, splitFill(paint)] as const))
	);
	const color = $derived(shared((paint) => paint?.color));
	const opacity = $derived(shared((paint) => paint?.opacity));
	const fill = $derived(color === undefined ? undefined : joinFill(color, opacity ?? FULL_OPACITY));

	function shared<Value>(read: (paint: FillParts | undefined) => Value): Value | undefined {
		const values = [...parts.values()].map(read);
		return values.every((value) => value === values[0]) ? values[0] : undefined;
	}

	function buildPaints(change: (current: FillParts | undefined) => FillParts): Map<Key, string> {
		return new Map(
			[...parts].map(([key, current]) => {
				const next = change(current);
				return [key, joinFill(next.color, next.opacity)];
			})
		);
	}

	function withColor(input: HexInput) {
		return buildPaints((current) => ({
			color: input.color,
			opacity: input.opacity ?? current?.opacity ?? FULL_OPACITY
		}));
	}

	function withOpacity(value: number) {
		return buildPaints((current) => ({
			color: current?.color ?? color ?? initial,
			opacity: value
		}));
	}
</script>

<div class="row">
	<ColorField
		{label}
		{color}
		{fill}
		{disabled}
		{reason}
		onpreview={(value: string) => onpreview(withColor({ color: value }))}
		{oncancel}
		oncommit={(input: HexInput) => oncommit(withColor(input))}
	/>
	<NumberField
		label={m.studio_paint_opacity({ title: label })}
		icon={Blend}
		value={opacity}
		mixed={opacity === undefined}
		unit="%"
		min={0}
		max={FULL_OPACITY}
		{disabled}
		{reason}
		onpreview={(value: number) => onpreview(withOpacity(value))}
		{oncancel}
		oncommit={(value: number) => oncommit(withOpacity(value))}
	/>
	{@render trailing?.()}
</div>

<style>
	.row {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr)) var(--studio-field-height);
		align-items: start;
		gap: var(--studio-gap-3);
	}
</style>
