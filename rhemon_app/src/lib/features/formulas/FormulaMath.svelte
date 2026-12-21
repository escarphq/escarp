<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<svelte:options namespace="mathml" />

<script lang="ts">
	import './formula-math.css';
	import type { MathTree, RenderedFormula } from './math-tree.ts';

	interface Props {
		formula: RenderedFormula;
		alt?: string;
	}

	let { formula, alt }: Props = $props();
</script>

{#snippet trees(children: readonly MathTree[])}
	{#each children as child, index (index)}{#if typeof child === 'string'}{child}{:else}<svelte:element
				this={child.tag}
				{...child.attributes}
			>
				{@render trees(child.children)}
			</svelte:element>{/if}{/each}
{/snippet}

<math class="formula-math" display={formula.display} aria-label={alt || undefined}>
	{@render trees(formula.children)}
</math>
