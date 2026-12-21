<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { hasInlineContent } from '#lib/features/documents/content.ts';
	import type { FormulaNode } from '#lib/features/documents/types.ts';
	import FormulaBlock from '#lib/features/formulas/FormulaBlock.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale, getTextDirection } from '#lib/paraglide/runtime.js';
	import type { NodeProps } from '../context.ts';
	import Frame from '../Frame.svelte';
	import InlineContent from '../InlineContent.svelte';

	let { id, node, context }: NodeProps<FormulaNode> = $props();

	const tex = $derived(typeof node.tex === 'string' ? node.tex.trim() : '');
	const alt = $derived(typeof node.alt === 'string' ? node.alt : undefined);
	const formula = $derived(tex === '' ? undefined : context.resolveFormula(node.tex, 'block'));
</script>

<Frame {id} {node} {context} kind="block">
	<figure class="formula">
		{#if formula}
			<FormulaBlock {formula} {alt} />
		{:else}
			<div class="source">
				{#if tex !== ''}
					<pre dir="ltr"><code>{tex}</code></pre>
				{/if}
				<p class="hint" lang={getLocale()} dir={getTextDirection()}>
					{tex === '' ? m.reader_formula_empty() : m.reader_formula_unrendered()}
				</p>
			</div>
		{/if}
		{#if hasInlineContent(node.caption)}
			<figcaption><InlineContent content={node.caption} {context} /></figcaption>
		{/if}
	</figure>
</Frame>

<style>
	.formula {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-2);
		color: var(--type-color, inherit);
		font-size: var(
			--type-size,
			max(var(--font-size-sm), calc(var(--font-size-lg) * var(--canvas-scale, 1)))
		);
		text-align: var(--type-align, center);
	}

	.source {
		display: grid;
		gap: var(--space-1);
		text-align: start;
	}

	pre {
		font-family: var(--font-family-mono);
		font-size: max(var(--font-size-xs), calc(var(--font-size-sm) * var(--canvas-scale, 1)));
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}

	.hint {
		color: var(--color-text-muted);
		font-size: var(--font-size-xs);
	}

	figcaption {
		font-size: max(var(--font-size-xs), calc(var(--font-size-sm) * var(--canvas-scale, 1)));
		line-height: var(--line-height-snug);
	}
</style>
