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

	let { editor, box, class: className, children }: Props = $props();

	const center = $derived(editor.toScreen(boxCenter(box)));
	const width = $derived(box.width * editor.screenScale);
	const height = $derived(box.height * editor.screenScale);
</script>

<g transform="translate({center.x} {center.y}) rotate({box.rotation})">
	<rect class={className} x={-width / 2} y={-height / 2} {width} {height} />
	{@render children?.({ width, height })}
</g>
