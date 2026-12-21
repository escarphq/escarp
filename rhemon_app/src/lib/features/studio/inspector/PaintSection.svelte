<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts" generics="Key">
	import { m } from '#lib/paraglide/messages.js';
	import { toInlineLabel } from '../inline-label.ts';
	import Minus from '@lucide/svelte/icons/minus';
	import Plus from '@lucide/svelte/icons/plus';
	import type { Snippet } from 'svelte';
	import IconButton from '../ui/IconButton.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import PaintFields from './PaintFields.svelte';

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

	const empty = $derived(removable && [...paints.values()].every((paint) => paint === undefined));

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
		<PaintFields
			label={title}
			{paints}
			{initial}
			{disabled}
			{reason}
			{onpreview}
			{oncancel}
			{oncommit}
		/>
		{@render children?.()}
	{/if}
</PanelSection>
