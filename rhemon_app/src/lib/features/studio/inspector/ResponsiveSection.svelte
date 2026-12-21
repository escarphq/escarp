<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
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
					? m.studio_responsive_frame({
							width: placement.frame.width,
							height: placement.frame.height,
							x: placement.frame.x,
							y: placement.frame.y
						})
					: m.studio_responsive_own_frames();
			case 'inherited':
				return m.studio_document_scaled_from({
					label: BREAKPOINT_LABELS[placement.source ?? 'wide']
				});
			case 'flow':
				return m.studio_layout_mode_flow();
			case 'missing':
				return m.studio_responsive_not_placed();
			case 'mixed':
				return m.studio_color_mixed();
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

<PanelSection title={m.studio_responsive_title()} note={m.studio_responsive_note()}>
	<BreakpointList
		label={m.studio_responsive_breakpoints()}
		{items}
		active={editor.breakpoint}
		onselect={(breakpoint: Breakpoint) => session.setBreakpoint(breakpoint)}
	/>
</PanelSection>
