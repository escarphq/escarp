<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import type { Stroke } from '#lib/features/documents/types.ts';
	import type { DrawingToolId } from '../drawing/drawing.svelte.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import PaintSection from './PaintSection.svelte';
	import StrokeSection from './StrokeSection.svelte';
	import { DEFAULT_ACCENT_FILL } from '../style/default-colors.ts';

	interface Props {
		tool: DrawingToolId;
	}

	let { tool }: Props = $props();

	const { drawing } = getStudioSession();

	const INITIAL_FILL = DEFAULT_ACCENT_FILL;

	function setStroke(strokes: ReadonlyMap<DrawingToolId, Stroke | undefined>) {
		drawing.style = { ...drawing.style, stroke: strokes.get(tool) };
	}

	function setFill(fills: ReadonlyMap<DrawingToolId, string | undefined>) {
		drawing.style = { ...drawing.style, fill: fills.get(tool) };
	}
</script>

<StrokeSection
	strokes={new Map([[tool, drawing.toolStyle.stroke]])}
	removable={tool === 'pen'}
	onpreview={setStroke}
	oncancel={() => {}}
	oncommit={setStroke}
/>
{#if tool === 'pen'}
	<PaintSection
		title={m.studio_inspector_fill()}
		paints={new Map([[tool, drawing.style.fill]])}
		removable
		initial={INITIAL_FILL}
		onpreview={setFill}
		oncancel={() => {}}
		oncommit={setFill}
	/>
{/if}
