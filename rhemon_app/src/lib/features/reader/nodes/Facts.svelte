<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { listFactEntries } from '#lib/features/documents/content.ts';
	import type { FactsNode } from '#lib/features/documents/types.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { NodeProps } from '../context.ts';
	import Frame from '../Frame.svelte';
	import InlineContent from '../InlineContent.svelte';

	let { id, node, context }: NodeProps<FactsNode> = $props();

	const entries = $derived(listFactEntries(node.entries));
</script>

<Frame {id} {node} {context} kind="aside">
	<aside class="facts" aria-label={m.reader_key_facts()}>
		<dl>
			{#each entries as entry, index (index)}
				<div class="fact">
					<dt><InlineContent content={entry.label} {context} /></dt>
					<dd><InlineContent content={entry.value} {context} /></dd>
				</div>
			{/each}
		</dl>
	</aside>
</Frame>

<style>
	.facts {
		padding: var(--space-2) var(--space-4);
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
		color: var(--type-color, inherit);
		font-family: var(--type-font, inherit);
		font-size: var(
			--type-size,
			max(var(--font-size-xs), calc(var(--font-size-sm) * var(--canvas-scale, 1)))
		);
		font-weight: var(--type-weight, inherit);
		line-height: var(--type-line-height, var(--line-height-snug));
		letter-spacing: var(--type-letter-spacing, normal);
		text-align: var(--type-align, start);
	}

	.fact {
		display: grid;
		grid-template-columns: minmax(0, 2fr) minmax(0, 3fr);
		gap: var(--space-3);
		padding-block: var(--space-2);
	}

	.fact + .fact {
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	dt {
		color: var(--type-color, var(--color-text-muted));
		font-weight: var(--type-weight, var(--font-weight-medium));
	}

	dd {
		overflow-wrap: break-word;
	}
</style>
