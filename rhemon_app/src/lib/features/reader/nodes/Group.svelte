<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolveAutoLayouts, resolveLayouts } from '#lib/features/documents/layout.ts';
	import type { GroupNode } from '#lib/features/documents/types.ts';
	import { findFrameLayouts, type NodeProps } from '../context.ts';
	import Frame from '../Frame.svelte';
	import { formatGroupStyle, listGroupLayoutClasses } from '../layout-style.ts';
	import NodeChildren from '../NodeChildren.svelte';

	let { id, node, context }: NodeProps<GroupNode> = $props();

	const freeLayouts = $derived(resolveLayouts(node));
	const autoLayouts = $derived(resolveAutoLayouts(node));
	const layoutClasses = $derived(listGroupLayoutClasses(freeLayouts, autoLayouts));
	const style = $derived(formatGroupStyle(freeLayouts, autoLayouts, context.canvasHeights.get(id)));
</script>

<Frame
	{id}
	frames={node.frames}
	layouts={findFrameLayouts(context, id)}
	trims={context.frameTrims.get(id)}
	kind="group"
>
	<div class={['group', layoutClasses]} style={style || undefined}>
		<div class="group-canvas">
			<NodeChildren {id} {context} />
		</div>
	</div>
</Frame>
