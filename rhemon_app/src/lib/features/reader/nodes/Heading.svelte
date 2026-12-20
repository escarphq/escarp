<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { HeadingNode } from '#lib/features/documents/types.ts';
	import { findFrameLayouts, type NodeProps } from '../context.ts';
	import Frame from '../Frame.svelte';
	import InlineContent from '../InlineContent.svelte';

	const SECTION_HEADING_LEVEL = 2;

	let { id, node, context }: NodeProps<HeadingNode> = $props();

	const level = $derived(context.headingLevels.get(id) ?? SECTION_HEADING_LEVEL);
</script>

<Frame
	{id}
	frames={node.frames}
	layouts={findFrameLayouts(context, id)}
	trims={context.frameTrims.get(id)}
	kind="heading"
>
	<svelte:element this={`h${level}`} {id} class={['heading', `level-${level}`]}>
		<InlineContent content={node.content} {context} />
	</svelte:element>
</Frame>

<style>
	.heading {
		--heading-size: var(--font-size-md);
		--heading-min-size: var(--font-size-md);

		scroll-margin-block-start: var(--space-5);
		font-family: var(--font-family-sans);
		font-size: max(var(--heading-min-size), calc(var(--heading-size) * var(--canvas-scale, 1)));
		font-weight: var(--font-weight-semibold);
		line-height: var(--line-height-tight);
		overflow-wrap: break-word;
	}

	.level-1 {
		--heading-size: var(--font-size-title);
		--heading-min-size: var(--font-size-2xl);

		letter-spacing: var(--letter-spacing-tight);
	}

	.level-2 {
		--heading-size: var(--font-size-xl);
		--heading-min-size: var(--font-size-lg);

		padding-block-end: var(--space-2);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	.level-3 {
		--heading-size: var(--font-size-lg);
	}
</style>
