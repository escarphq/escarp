<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Breakpoint, DocumentNode } from '#lib/features/documents/types.ts';
	import { BREAKPOINT_LABELS, getStudioSession } from '../session/studio-session.svelte.ts';
	import PanelSection from '../ui/PanelSection.svelte';
	import BreakpointList from './BreakpointList.svelte';
	import type { BreakpointItem } from './breakpoints.ts';
	import { listPlacements, type Placement } from './placements.ts';

	interface Props {
		nodes: readonly DocumentNode[];
	}

	let { nodes }: Props = $props();

	const session = getStudioSession();
	const { editor } = session;

	function describePlacement(placement: Placement): string {
		switch (placement.status) {
			case 'own':
				return placement.frame
					? `${placement.frame.width} × ${placement.frame.height} at ${placement.frame.x}, ${placement.frame.y}`
					: 'Own frames';
			case 'inherited':
				return `Scaled from ${BREAKPOINT_LABELS[placement.source ?? 'wide']}`;
			case 'flow':
				return 'Reading flow';
			case 'missing':
				return 'Not placed';
			case 'mixed':
				return 'Mixed';
		}
	}

	const items: BreakpointItem[] = $derived(
		listPlacements(editor.layouts, nodes).map((placement) => ({
			breakpoint: placement.breakpoint,
			detail: describePlacement(placement),
			muted: placement.status !== 'own'
		}))
	);
</script>

<PanelSection
	title="Responsive"
	note="Each breakpoint uses its own frame, scales the Desktop layout or falls back to reading flow."
>
	<BreakpointList
		label="Breakpoints"
		{items}
		active={editor.breakpoint}
		onselect={(breakpoint: Breakpoint) => session.setBreakpoint(breakpoint)}
	/>
</PanelSection>
