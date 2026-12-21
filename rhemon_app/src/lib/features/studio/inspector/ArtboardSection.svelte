<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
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

	const WIDTH_REASON = m.studio_artboard_width_reason();
	const HEIGHT_REASON = m.studio_artboard_height_reason();

	const options = INSPECTED_BREAKPOINTS.map((breakpoint) => ({
		value: breakpoint,
		label: BREAKPOINT_LABELS[breakpoint],
		icon: BREAKPOINT_ICONS[breakpoint]
	}));

	const width = $derived(editor.articleLayout?.width ?? editor.stageWidth);
	const height = $derived(editor.articleHeight);
</script>

<PanelSection title={m.studio_inspector_canvas()}>
	<Segmented
		label={m.studio_menu_breakpoint()}
		{options}
		value={editor.breakpoint}
		onchange={(breakpoint: Breakpoint) => session.setBreakpoint(breakpoint)}
	/>
	<div class="pair">
		<NumberField
			label={m.studio_artboard_width()}
			prefix="W"
			value={width}
			unit="px"
			disabled
			reason={WIDTH_REASON}
		/>
		<NumberField
			label={m.studio_artboard_height()}
			prefix="H"
			value={height}
			unit={height === undefined ? undefined : 'px'}
			placeholder={m.studio_artboard_auto()}
			disabled
			reason={HEIGHT_REASON}
		/>
	</div>
	<PropertyList
		properties={[
			{ label: m.studio_artboard_layout(), value: LAYOUT_MODE_LABELS[editor.articleLayoutMode] }
		]}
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
