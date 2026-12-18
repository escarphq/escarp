<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Breakpoint } from '#lib/features/documents/types.ts';
	import { BREAKPOINT_LABELS, getStudioSession } from '../session/studio-session.svelte.ts';
	import FieldRow from '../ui/FieldRow.svelte';
	import NumberField from '../ui/NumberField.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import Segmented from '../ui/Segmented.svelte';
	import { BREAKPOINT_ICONS } from './breakpoints.ts';
	import { describeLayoutMode, LAYOUT_MODE_LABELS } from './layout-notes.ts';
	import { INSPECTED_BREAKPOINTS } from './placements.ts';

	const session = getStudioSession();
	const { editor } = session;

	const SIZE_REASON = 'Canvas sizes change with layout editing, which arrives later.';

	const options = INSPECTED_BREAKPOINTS.map((breakpoint) => ({
		value: breakpoint,
		label: BREAKPOINT_LABELS[breakpoint],
		icon: BREAKPOINT_ICONS[breakpoint]
	}));

	const width = $derived(editor.layout?.width ?? editor.stageWidth);
	const height = $derived(editor.layout?.height);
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
			reason={SIZE_REASON}
		/>
		<NumberField
			label="Canvas height"
			prefix="H"
			value={height}
			unit={height === undefined ? undefined : 'px'}
			placeholder="Auto"
			disabled
			reason={SIZE_REASON}
		/>
	</div>
	<FieldRow label="Layout">
		<span class={['mode', editor.layoutMode]}>{LAYOUT_MODE_LABELS[editor.layoutMode]}</span>
	</FieldRow>
	<p class="note">{describeLayoutMode(editor.layoutMode, editor.breakpoint)}</p>
</PanelSection>

<style>
	.pair {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: var(--studio-gap-3);
	}

	.mode {
		justify-self: start;
		padding: var(--studio-gap-1) var(--studio-gap-3);
		border-radius: var(--studio-radius);
		background-color: var(--studio-raised);
		color: var(--studio-text-muted);
		font-size: var(--studio-font-size-sm);
	}

	.own {
		color: var(--studio-text);
	}

	.note {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>
