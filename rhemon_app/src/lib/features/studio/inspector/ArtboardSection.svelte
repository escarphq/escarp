<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Breakpoint } from '#lib/features/documents/types.ts';
	import { BREAKPOINT_LABELS, getStudioSession } from '../session/studio-session.svelte.ts';
	import NumberField from '../ui/NumberField.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import PropertyList from '../ui/PropertyList.svelte';
	import Segmented from '../ui/Segmented.svelte';
	import { BREAKPOINT_ICONS } from './breakpoints.ts';
	import { describeLayoutMode, LAYOUT_MODE_LABELS } from './layout-notes.ts';
	import { INSPECTED_BREAKPOINTS } from './placements.ts';

	const session = getStudioSession();
	const { editor } = session;

	const WIDTH_REASON = 'Canvas widths change with layout editing, which arrives later.';
	const HEIGHT_REASON = 'The canvas grows and shrinks with its elements.';

	const options = INSPECTED_BREAKPOINTS.map((breakpoint) => ({
		value: breakpoint,
		label: BREAKPOINT_LABELS[breakpoint],
		icon: BREAKPOINT_ICONS[breakpoint]
	}));

	const width = $derived(editor.articleLayout?.width ?? editor.stageWidth);
	const height = $derived(editor.articleHeight);
</script>

<PanelSection title="Canvas">
	<Segmented
		label="Breakpoint"
		{options}
		value={editor.breakpoint}
		onchange={(breakpoint: Breakpoint) => session.setBreakpoint(breakpoint)}
	/>
	<div class="pair">
		<NumberField
			label="Canvas width"
			prefix="W"
			value={width}
			unit="px"
			disabled
			reason={WIDTH_REASON}
		/>
		<NumberField
			label="Canvas height"
			prefix="H"
			value={height}
			unit={height === undefined ? undefined : 'px'}
			placeholder="Auto"
			disabled
			reason={HEIGHT_REASON}
		/>
	</div>
	<PropertyList
		properties={[{ label: 'Layout', value: LAYOUT_MODE_LABELS[editor.articleLayoutMode] }]}
	/>
	<p class="note">{describeLayoutMode(editor.articleLayoutMode, editor.breakpoint)}</p>
</PanelSection>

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
