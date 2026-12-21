<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { RedactedNode } from '#lib/features/documents/types.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale, getTextDirection } from '#lib/paraglide/runtime.js';
	import { findFrameLayouts, type NodeProps } from '../context.ts';
	import Frame from '../Frame.svelte';

	let { id, node, context }: NodeProps<RedactedNode> = $props();
</script>

<Frame
	{id}
	frames={node.frames}
	layouts={findFrameLayouts(context, id)}
	trims={context.frameTrims.get(id)}
	kind="text"
>
	<p class="redacted" lang={getLocale()} dir={getTextDirection()}>{m.reader_content_removed()}</p>
</Frame>

<style>
	.redacted {
		padding: var(--space-3) var(--space-4);
		border: var(--border-width-thin) dashed var(--color-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface-muted);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		font-style: italic;
	}
</style>
