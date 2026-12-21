<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { NodeId, PlaceableNode } from '#lib/features/documents/types.ts';
	import { findFrameLayouts, type RenderContext } from './context.ts';
	import { formatFrameStyle, listPlacedClasses } from './layout-style.ts';

	interface Props {
		id: NodeId;
		node: PlaceableNode;
		context: RenderContext;
		kind: 'heading' | 'text' | 'aside' | 'block' | 'chart' | 'decoration' | 'path' | 'group';
		decorative?: boolean;
		children: Snippet;
	}

	let { id, node, context, kind, decorative = kind === 'decoration', children }: Props = $props();

	const layouts = $derived(findFrameLayouts(context, id));
	const style = $derived(formatFrameStyle(node.frames, layouts, context.frameTrims.get(id)));
	const placedClasses = $derived(listPlacedClasses(node.frames, layouts));
</script>

<div
	class={['frame', `frame-${kind}`, placedClasses]}
	data-node-id={id}
	style={style || undefined}
	aria-hidden={decorative ? 'true' : undefined}
>
	{@render children()}
</div>
