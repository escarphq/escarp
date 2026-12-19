<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { ResolvedLayouts } from '#lib/features/documents/layout.ts';
	import type { Frames, NodeId } from '#lib/features/documents/types.ts';
	import { formatFrameStyle, listPlacedClasses } from './layout-style.ts';

	interface Props {
		id: NodeId;
		frames: Frames | undefined;
		layouts: ResolvedLayouts;
		kind: 'heading' | 'text' | 'aside' | 'decoration' | 'path' | 'group';
		decorative?: boolean;
		children: Snippet;
	}

	let { id, frames, layouts, kind, decorative = kind === 'decoration', children }: Props = $props();

	const style = $derived(formatFrameStyle(frames, layouts));
	const placedClasses = $derived(listPlacedClasses(frames, layouts));
</script>

<div
	class={['frame', `frame-${kind}`, placedClasses]}
	data-node-id={id}
	style={style || undefined}
	aria-hidden={decorative ? 'true' : undefined}
>
	{@render children()}
</div>
