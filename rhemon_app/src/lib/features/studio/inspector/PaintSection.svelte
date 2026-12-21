<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts" generics="Key">
	import { m } from '#lib/paraglide/messages.js';
	import { toInlineLabel } from '../inline-label.ts';
	import Blend from '@lucide/svelte/icons/blend';
	import Minus from '@lucide/svelte/icons/minus';
	import Plus from '@lucide/svelte/icons/plus';
	import type { Snippet } from 'svelte';
	import IconButton from '../ui/IconButton.svelte';
	import NumberField from '../ui/NumberField.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import ColorField from './ColorField.svelte';
	import { joinFill, splitFill, type FillParts, type HexInput } from './fill.ts';

	interface Props {
		title: string;
		paints: ReadonlyMap<Key, string | undefined>;
		removable?: boolean;
		initial?: string;
		disabled?: boolean;
		reason?: string;
		children?: Snippet;
		onpreview: (paints: Map<Key, string>) => void;
		oncancel: () => void;
		oncommit: (paints: Map<Key, string | undefined>) => void;
	}

	const FULL_OPACITY = 100;

	let {
		title,
		paints,
		removable = false,
		initial = '#000000',
		disabled = false,
		reason,
		children,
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
	const empty = $derived(removable && [...paints.values()].every((paint) => paint === undefined));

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

	function setAll(paint: string | undefined) {
		oncommit(new Map([...paints.keys()].map((key) => [key, paint])));
	}
</script>

{#snippet toggle()}
	<IconButton
		icon={empty ? Plus : Minus}
		label={empty
			? m.studio_paint_add({ title: toInlineLabel(title) })
			: m.studio_paint_remove({ title: toInlineLabel(title) })}
		size="sm"
		{disabled}
		{reason}
		onclick={() => setAll(empty ? initial : undefined)}
	/>
{/snippet}

<PanelSection {title} actions={removable ? toggle : undefined}>
	{#if !empty}
		<div class="row">
			<ColorField
				label={title}
				{color}
				{fill}
				{disabled}
				{reason}
				onpreview={(value: string) => onpreview(withColor({ color: value }))}
				{oncancel}
				oncommit={(input: HexInput) => oncommit(withColor(input))}
			/>
			<NumberField
				label="{title} opacity"
				icon={Blend}
				value={opacity}
				mixed={opacity === undefined}
				unit="%"
				min={0}
				max={FULL_OPACITY}
				{disabled}
				{reason}
				oncommit={(value: number) => oncommit(withOpacity(value))}
			/>
		</div>
		{@render children?.()}
	{/if}
</PanelSection>

<style>
	.row {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr)) var(--studio-field-height);
		align-items: start;
		gap: var(--studio-gap-3);
	}
</style>
