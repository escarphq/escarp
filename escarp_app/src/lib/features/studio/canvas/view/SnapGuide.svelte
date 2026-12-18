<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { CanvasEditor } from '../canvas-editor.svelte.ts';
	import type { Guide } from '../snapping.ts';

	interface Props {
		editor: CanvasEditor;
		guide: Guide;
	}

	let { editor, guide }: Props = $props();

	const start = $derived(
		editor.toScreen(
			guide.axis === 'x'
				? { x: guide.position, y: guide.start }
				: { x: guide.start, y: guide.position }
		)
	);
	const end = $derived(
		editor.toScreen(
			guide.axis === 'x' ? { x: guide.position, y: guide.end } : { x: guide.end, y: guide.position }
		)
	);
</script>

<line class="snap-guide" x1={start.x} y1={start.y} x2={end.x} y2={end.y} />

<style>
	.snap-guide {
		stroke: var(--studio-accent);
		stroke-width: 1;
	}
</style>
