<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { CanvasEditor } from '../canvas-editor.svelte.ts';
	import { boxCenter, type Box } from '../geometry.ts';

	interface Props {
		editor: CanvasEditor;
		box: Box;
		class?: string;
		children?: Snippet<[{ width: number; height: number }]>;
	}

	const PIXEL_CENTER = 0.5;

	let { editor, box, class: className, children }: Props = $props();

	const geometry = $derived.by(() => {
		const center = editor.toScreen(boxCenter(box));
		const width = box.width * editor.screenScale;
		const height = box.height * editor.screenScale;
		if (box.rotation !== 0) return { center, width, height };
		const left = Math.round(center.x - width / 2);
		const top = Math.round(center.y - height / 2);
		const right = Math.round(center.x + width / 2);
		const bottom = Math.round(center.y + height / 2);
		return {
			center: { x: (left + right) / 2 + PIXEL_CENTER, y: (top + bottom) / 2 + PIXEL_CENTER },
			width: right - left,
			height: bottom - top
		};
	});
	const { center, width, height } = $derived(geometry);
</script>

<g transform="translate({center.x} {center.y}) rotate({box.rotation})">
	<rect class={className} x={-width / 2} y={-height / 2} {width} {height} />
	{@render children?.({ width, height })}
</g>
